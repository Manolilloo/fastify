package app.fastify

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.content.pm.PackageInstaller.SessionParams
import android.os.Build
import android.util.Log
import java.io.File
import kotlin.concurrent.thread

/**
 * Pone la versión nueva, que Rust ya ha bajado y comprobado. Android exige además que lleve la misma firma que la instalada.
 * La primera vez pide permiso para instalar desde Fastify; después puede ponerla sin preguntar.
 */
class Version : BroadcastReceiver() {
  override fun onReceive(c: Context, i: Intent) {
    if (i.action == Intent.ACTION_MY_PACKAGE_REPLACED) return avisa(c)
    val como = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
    val cual = i.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1)
    Log.i("Fastify", "versión nueva: sesión $cual, estado $como, delante ${delante != null}, ${i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
    // Una sesión que ya se cambió por otra: lo que le pase no importa.
    if (cual != sesion) return
    val preguntado = pregunta != null
    if (como != PackageInstaller.STATUS_PENDING_USER_ACTION) pregunta = null
    when (como) {
      PackageInstaller.STATUS_PENDING_USER_ACTION -> {
        @Suppress("DEPRECATION") val p = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
        if (p == null) return Puente.noInstalada("Android no ha podido preguntar. Prueba otra vez.")
        pregunta = p
        vista = false
        // Con otra pantalla encima (Play Protect), Android calla y no la enseña: se guarda para cuando se vuelva.
        delante?.let { ensena(it) }
      }
      PackageInstaller.STATUS_SUCCESS -> {}
      // Sin haber preguntado, no lo ha parado la persona: este móvil no deja ponerla en silencio. Otra vez, preguntando.
      PackageInstaller.STATUS_FAILURE_ABORTED -> {
        val otra = archivo
        if (!callada || preguntado || otra == null) return Puente.noInstalada("")
        apuntes(c).edit().putBoolean(PREGUNTA, true).apply()
        // Copiarla tarda: fuera del hilo de la pantalla.
        thread { instala(c.applicationContext, otra).let { if (it.isNotEmpty()) Puente.noInstalada(it) } }
      }
      PackageInstaller.STATUS_FAILURE_BLOCKED -> Puente.noInstalada("El móvil la ha parado al revisarla. Prueba otra vez y elige instalar de todas formas.")
      PackageInstaller.STATUS_FAILURE_STORAGE -> Puente.noInstalada("No cabe la versión nueva. Haz sitio y prueba otra vez.")
      else -> {
        Puente.registra("versión nueva: $como ${i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
        Puente.noInstalada("Android no ha podido poner la versión nueva.")
      }
    }
  }

  companion object {
    private const val AVISO = 2
    /** La instalación en marcha, lo que Android quiere preguntar y si ya se ha visto. */
    @Volatile private var sesion = -1
    @Volatile private var pregunta: Intent? = null
    @Volatile private var vista = false
    @Volatile private var delante: Activity? = null

    /** La que se está poniendo, y si se ha pedido sin preguntar. */
    @Volatile private var archivo: File? = null
    @Volatile private var callada = false
    private const val PREGUNTA = "pregunta"
    private fun apuntes(c: Context) = c.getSharedPreferences("version", Context.MODE_PRIVATE)
    /**
     * Android deja que una app se ponga al día sin preguntar, pero el de Xiaomi la cancela con «Permission denied» después de
     * pasar por Play Protect (visto el 1-1-2027 en HyperOS 3). Ahí, y donde ya haya pasado, se pregunta desde el principio.
     */
    private fun puedeCallada(c: Context) = Build.VERSION.SDK_INT >= 31 && !apuntes(c).getBoolean(PREGUNTA, false) &&
      listOf(Build.MANUFACTURER, Build.BRAND).none { it.lowercase() in setOf("xiaomi", "redmi", "poco") }

    private fun ensena(a: Activity) {
      vista = true
      runCatching { a.startActivity(pregunta!!) }.onFailure { Puente.registra("versión nueva: $it"); Puente.noInstalada("Android no ha podido preguntar. Prueba otra vez.") }
    }
    /** Fastify vuelve a estar a la vista: si faltaba preguntar, ahora. */
    fun vuelve(a: Activity) {
      delante = a
      val p = pregunta ?: return
      if (!vista) return ensena(a)
      // Ya se enseñó y se ha vuelto sin que Android diga nada: el botón tiene que valer otra vez.
      a.window.decorView.postDelayed({ if (pregunta === p && delante != null) Puente.noInstalada("") }, 20_000)
    }
    fun seVa() { delante = null }

    /** Vacío si Android se ha hecho cargo; si no, lo que ha pasado. */
    fun instala(c: Context, nueva: File): String = runCatching {
      val quien = c.packageManager.packageInstaller
      // Sigue esperando un sí: se vuelve a preguntar lo mismo. Empezar de cero haría pasar otra vez por Play Protect.
      val a = delante
      if (a != null && pregunta != null && quien.getSessionInfo(sesion) != null) {
        a.runOnUiThread { ensena(a) }
        return ""
      }
      pregunta = null
      archivo = nueva
      callada = puedeCallada(c)
      // Las que se quedaron a medias.
      quien.mySessions.forEach { runCatching { quien.abandonSession(it.sessionId) } }
      val como = SessionParams(SessionParams.MODE_FULL_INSTALL).apply {
        setAppPackageName(c.packageName)
        setSize(nueva.length())
        if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(if (callada) SessionParams.USER_ACTION_NOT_REQUIRED else SessionParams.USER_ACTION_REQUIRED)
      }
      val n = quien.createSession(como)
      sesion = n
      quien.openSession(n).use { s ->
        s.openWrite("fastify", 0, nueva.length()).use { o -> nueva.inputStream().use { it.copyTo(o) }; s.fsync(o) }
        val mudable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        s.commit(PendingIntent.getBroadcast(c, n, Intent(c, Version::class.java), PendingIntent.FLAG_UPDATE_CURRENT or mudable).intentSender)
      }
      ""
    }.getOrElse { Puente.registra("versión nueva: $it"); "No se ha podido poner la versión nueva." }

    /** Android cierra la app al cambiarla y no deja abrirla sola: se avisa de que ya está. */
    private fun avisa(c: Context) {
      val avisos = c.getSystemService(NotificationManager::class.java)
      avisos.createNotificationChannel(NotificationChannel("version", "Versiones nuevas", NotificationManager.IMPORTANCE_DEFAULT))
      val abrir = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
      avisos.notify(AVISO, Notification.Builder(c, "version").setSmallIcon(R.drawable.aviso).setAutoCancel(true)
        .setContentTitle("Fastify ${BuildConfig.VERSION_NAME} ya está puesta").setContentText("Toca para abrirla.").setContentIntent(abrir).build())
    }
    fun leida(c: Context) = c.getSystemService(NotificationManager::class.java).cancel(AVISO)
  }
}
