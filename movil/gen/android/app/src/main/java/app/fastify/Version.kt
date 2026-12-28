package app.fastify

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
import java.io.File

/**
 * Pone la versión nueva, que Rust ya ha bajado y comprobado. Android exige además que lleve la misma firma que la instalada.
 * La primera vez pide permiso para instalar desde Fastify; después puede ponerla sin preguntar.
 */
class Version : BroadcastReceiver() {
  override fun onReceive(c: Context, i: Intent) {
    if (i.action == Intent.ACTION_MY_PACKAGE_REPLACED) return avisa(c)
    when (val como = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
      PackageInstaller.STATUS_PENDING_USER_ACTION -> {
        @Suppress("DEPRECATION") val pregunta = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
        runCatching { c.startActivity(pregunta!!.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
          .onFailure { Puente.noInstalada("Android no ha dejado preguntar. Prueba otra vez con Fastify abierta.") }
      }
      PackageInstaller.STATUS_SUCCESS -> {}
      PackageInstaller.STATUS_FAILURE_ABORTED -> Puente.noInstalada("")
      PackageInstaller.STATUS_FAILURE_STORAGE -> Puente.noInstalada("No cabe la versión nueva. Haz sitio y prueba otra vez.")
      else -> {
        Puente.registra("versión nueva: $como ${i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
        Puente.noInstalada("Android no ha podido poner la versión nueva.")
      }
    }
  }

  companion object {
    private const val AVISO = 2

    /** Vacío si Android se ha hecho cargo; si no, lo que ha pasado. */
    fun instala(c: Context, archivo: File): String = runCatching {
      val quien = c.packageManager.packageInstaller
      // Las que se quedaron a medias.
      quien.mySessions.forEach { runCatching { quien.abandonSession(it.sessionId) } }
      val como = SessionParams(SessionParams.MODE_FULL_INSTALL).apply {
        setAppPackageName(c.packageName)
        setSize(archivo.length())
        if (Build.VERSION.SDK_INT >= 31) setRequireUserAction(SessionParams.USER_ACTION_NOT_REQUIRED)
      }
      val n = quien.createSession(como)
      quien.openSession(n).use { s ->
        s.openWrite("fastify", 0, archivo.length()).use { o -> archivo.inputStream().use { it.copyTo(o) }; s.fsync(o) }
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
    fun vista(c: Context) = c.getSystemService(NotificationManager::class.java).cancel(AVISO)
  }
}
