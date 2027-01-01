package app.fastify

import android.Manifest
import android.annotation.SuppressLint
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.view.HapticFeedbackConstants
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  /** Lo de atrás lo decide la interfaz: cerrar una hoja, volver o salir. */
  override val handleBackNavigation = false

  @Volatile private var margenes = "0,0,0"

  override fun onCreate(savedInstanceState: Bundle?) {
    // Fastify siempre es oscuro: la hora y la batería, en blanco.
    enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
    super.onCreate(savedInstanceState)
    Puente.abierta(this)
    Version.leida(this)
    // Android puede dejar una app a 60 aunque la pantalla dé 90 o 120: se pide la más fluida, sin cambiar de resolución.
    @Suppress("DEPRECATION") val pantalla = (if (Build.VERSION.SDK_INT >= 30) display else windowManager.defaultDisplay) ?: return
    val ahora = pantalla.mode
    val mejor = pantalla.supportedModes.filter { it.physicalWidth == ahora.physicalWidth && it.physicalHeight == ahora.physicalHeight }.maxByOrNull { it.refreshRate } ?: return
    window.attributes = window.attributes.apply { preferredDisplayModeId = mejor.modeId }
  }

  override fun onResume() {
    super.onResume()
    Version.vuelve(this)
  }
  override fun onPause() {
    Version.seVa()
    super.onPause()
  }

  @SuppressLint("JavascriptInterface")
  override fun onWebViewCreate(webView: WebView) {
    if (BuildConfig.MIRA) WebView.setWebContentsDebuggingEnabled(true)
    webView.setBackgroundColor(getColor(R.color.fondo))
    webView.overScrollMode = WebView.OVER_SCROLL_NEVER
    webView.isVerticalScrollBarEnabled = false
    if (Build.VERSION.SDK_INT >= 35) webView.requestedFrameRate = View.REQUESTED_FRAME_RATE_CATEGORY_HIGH
    webView.addJavascriptInterface(Movil(webView), "Movil")
    ViewCompat.setOnApplyWindowInsetsListener(webView) { _, i ->
      val barras = i.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val teclado = i.getInsets(WindowInsetsCompat.Type.ime()).bottom
      val d = resources.displayMetrics.density
      margenes = "${barras.top / d},${barras.bottom / d},${teclado / d}"
      webView.evaluateJavascript("window.movil?.margenes('$margenes')", null)
      // Ya se han repartido: si la vista los contara otra vez, encogería sola al salir el teclado.
      WindowInsetsCompat.CONSUMED
    }
    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() = webView.evaluateJavascript("window.movil?.atras()") { hecho ->
        if (hecho != "true") moveTaskToBack(true)
      }
    })
  }

  /** Lo que la interfaz le pide a Android. */
  private inner class Movil(private val web: WebView) {
    @JavascriptInterface fun margenes() = margenes

    /** Un toque en la mano, del tipo que toque. Android los apaga solo si el usuario los tiene quitados. */
    @JavascriptInterface fun vibra(tipo: String) {
      val v = Build.VERSION.SDK_INT
      val como = when (tipo) {
        "tic" -> if (v >= 34) HapticFeedbackConstants.SEGMENT_FREQUENT_TICK else HapticFeedbackConstants.CLOCK_TICK
        "toma" -> if (v >= 30) HapticFeedbackConstants.GESTURE_START else HapticFeedbackConstants.VIRTUAL_KEY
        "si" -> if (v >= 30) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.VIRTUAL_KEY
        "paso" -> HapticFeedbackConstants.VIRTUAL_KEY
        else -> HapticFeedbackConstants.LONG_PRESS
      }
      web.post { web.performHapticFeedback(como) }
    }

    /** Permiso para la música guardada en el móvil. La carpeta va vacía si se ha dicho que no. */
    @JavascriptInterface fun pideMusica() = runOnUiThread {
      val permiso = if (Build.VERSION.SDK_INT >= 33) Manifest.permission.READ_MEDIA_AUDIO else Manifest.permission.READ_EXTERNAL_STORAGE
      requestPermissions(arrayOf(permiso)) { si ->
        val carpeta = if (si == true) Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC).path else ""
        web.evaluateJavascript("window.movil?.musica('$carpeta')", null)
      }
    }
  }
}
