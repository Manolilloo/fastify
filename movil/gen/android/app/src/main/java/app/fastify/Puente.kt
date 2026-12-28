package app.fastify

import android.app.Activity
import android.app.Application
import android.content.Intent
import android.net.ConnectivityManager
import android.util.Log
import com.chaquo.python.Python
import com.chaquo.python.android.AndroidPlatform
import java.io.File
import java.lang.ref.WeakReference
import java.util.zip.ZipInputStream
import org.json.JSONObject

/** El motor nace con el proceso, antes que ninguna pantalla. */
class Fastify : Application() {
  override fun onCreate() {
    super.onCreate()
    Puente.app = this
    System.loadLibrary("fastify_movil")
    Puente.arranca(filesDir.path)
  }
}

/** Lo que Rust le pide a Android, y al revés. */
object Puente {
  lateinit var app: Application
  @Volatile var ultimo = JSONObject()

  @JvmStatic external fun arranca(datos: String)
  @JvmStatic external fun manda(orden: String, ms: Long)
  @JvmStatic external fun noInstalada(motivo: String)

  /** Python tarda en arrancar: una vez, y solo si hace falta abrir algo de internet. */
  private val fuente by lazy {
    val carpeta = File(app.filesDir, "yt-dlp/${BuildConfig.YTDLP}")
    if (!File(carpeta, "listo").exists()) {
      carpeta.deleteRecursively()
      ZipInputStream(app.assets.open("yt-dlp.zip")).use { z ->
        generateSequence { z.nextEntry }.filter { !it.isDirectory }.forEach {
          val destino = File(carpeta, it.name)
          require(destino.canonicalPath.startsWith(carpeta.canonicalPath + File.separator))
          destino.parentFile!!.mkdirs()
          destino.outputStream().use { o -> z.copyTo(o) }
        }
      }
      File(carpeta, "listo").createNewFile()
    }
    if (!Python.isStarted()) Python.start(AndroidPlatform(app))
    Python.getInstance().getModule("fuente").apply { callAttr("prepara", carpeta.path, File(app.cacheDir, "yt-dlp").path) }
  }

  @JvmStatic fun abrir(id: String, formato: String): String {
    val t = System.nanoTime()
    val r = fuente.callAttr("abre", id, formato).toString()
    Log.i("Fastify", "abrir $id: ${(System.nanoTime() - t) / 1_000_000} ms, ${if (r.startsWith("{")) "bien" else r.take(200)}")
    return r
  }
  @JvmStatic fun version(): String = fuente.callAttr("version").toString()
  @JvmStatic fun registra(m: String): String { Log.e("Fastify", m); return "" }

  /** «hay»: si la app lleva la pieza de Discord. «abre»: la carga, si Discord está instalado. */
  @JvmStatic fun discord(orden: String): String {
    if (!BuildConfig.DISCORD) return ""
    if (orden == "hay") return "si"
    if (runCatching { app.packageManager.getPackageInfo("com.discord", 0) }.isFailure) return ""
    conDiscord = true
    return if (presenta()) "si" else ""
  }

  @Volatile private var conDiscord = false
  @Volatile private var pantalla = WeakReference<Activity>(null)

  /** La pieza de Discord saca de la pantalla el permiso para buscar su app: sin una, se cierra todo. */
  fun abierta(a: Activity) {
    pantalla = WeakReference(a)
    if (conDiscord) presenta()
  }
  /** Por su nombre, para que el proyecto compile también sin ella. La primera vez carga su librería. */
  private fun presenta(): Boolean {
    val a = pantalla.get() ?: return false
    Class.forName("com.discord.socialsdk.DiscordSocialSdkInit").getMethod("setEngineActivity", Activity::class.java).invoke(null, a)
    return true
  }

  /** Para bajar una versión nueva sin gastar los datos de nadie. */
  @JvmStatic fun sin_tarifa(): String = if (app.getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered) "" else "si"
  @JvmStatic fun instala(ruta: String): String = Version.instala(app, File(ruta))

  @JvmStatic fun estado(json: String): String {
    val s = JSONObject(json)
    ultimo = s
    val m = Musica.viva
    if (m != null) m.cambia(s)
    // Solo al empezar a sonar, que es cuando el usuario está delante.
    else if (s.getBoolean("suena")) app.startForegroundService(Intent(app, Musica::class.java))
    return ""
  }
}
