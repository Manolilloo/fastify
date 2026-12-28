package app.fastify

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import java.net.URL
import kotlin.concurrent.thread
import org.json.JSONObject

/** Mantiene la música viva con la pantalla apagada, y pone los mandos en la pantalla de bloqueo y los auriculares. */
class Musica : Service() {
  companion object { @Volatile var viva: Musica? = null }

  private val hilo = Handler(Looper.getMainLooper())
  private lateinit var sesion: MediaSession
  private lateinit var cpu: PowerManager.WakeLock
  private lateinit var wifi: WifiManager.WifiLock
  private lateinit var foco: AudioFocusRequest
  private val audio by lazy { getSystemService(AudioManager::class.java) }
  private var tengoFoco = false
  /** Se ha parado por una llamada o un aviso: al acabar, sigue sola. */
  private var volver = false
  private var portada: Bitmap? = null
  private var portadaDe: String? = null

  /** Al quitar los auriculares, nadie quiere que siga por el altavoz. */
  private val desenchufado = object : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) = Puente.manda("pausa", 0)
  }

  override fun onBind(i: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    getSystemService(NotificationManager::class.java)
      .createNotificationChannel(NotificationChannel("musica", "Lo que suena", NotificationManager.IMPORTANCE_LOW))
    sesion = MediaSession(this, "Fastify").apply {
      setCallback(object : MediaSession.Callback() {
        override fun onPlay() = Puente.manda("sigue", 0)
        override fun onPause() = Puente.manda("pausa", 0)
        override fun onStop() = Puente.manda("pausa", 0)
        override fun onSkipToNext() = Puente.manda("siguiente", 0)
        override fun onSkipToPrevious() = Puente.manda("anterior", 0)
        override fun onSeekTo(ms: Long) = Puente.manda("salta", ms)
      })
      isActive = true
    }
    cpu = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Fastify:musica")
    @Suppress("DEPRECATION")
    wifi = applicationContext.getSystemService(WifiManager::class.java).createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "Fastify:musica")
    listOf(cpu::setReferenceCounted, wifi::setReferenceCounted).forEach { it(false) }
    foco = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
      .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
      .setOnAudioFocusChangeListener({ c ->
        when (c) {
          AudioManager.AUDIOFOCUS_GAIN -> if (volver) { volver = false; Puente.manda("sigue", 0) }
          AudioManager.AUDIOFOCUS_LOSS -> { tengoFoco = false; volver = false; Puente.manda("pausa", 0) }
          AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> { volver = Puente.ultimo.optBoolean("suena"); Puente.manda("pausa", 0) }
        }
      }, hilo).build()
    registerReceiver(desenchufado, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), RECEIVER_NOT_EXPORTED)
    viva = this
  }

  override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
    startForeground(1, aviso(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
    cambia(Puente.ultimo)
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    viva = null
    unregisterReceiver(desenchufado)
    audio.abandonAudioFocusRequest(foco)
    if (cpu.isHeld) cpu.release()
    if (wifi.isHeld) wifi.release()
    sesion.release()
    super.onDestroy()
  }

  fun cambia(s: JSONObject) = hilo.post { pinta(s) }

  private fun pinta(s: JSONObject) {
    if (viva == null) return
    val suena = s.optBoolean("suena")
    if (suena && !tengoFoco) tengoFoco = audio.requestAudioFocus(foco) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
    if (suena) { cpu.acquire(); wifi.acquire() } else { if (cpu.isHeld) cpu.release(); if (wifi.isHeld) wifi.release() }
    if (s.optBoolean("parado", true)) { stopForeground(STOP_FOREGROUND_REMOVE); stopSelf(); return }
    val url = s.optString("portada").takeIf { it.startsWith("https://") }
    if (url != portadaDe) { portadaDe = url; portada = null; if (url != null) baja(url) }
    sesion.setMetadata(MediaMetadata.Builder()
      .putString(MediaMetadata.METADATA_KEY_TITLE, s.optString("titulo"))
      .putString(MediaMetadata.METADATA_KEY_ARTIST, s.optString("artista"))
      .putLong(MediaMetadata.METADATA_KEY_DURATION, s.optLong("dura", -1))
      .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, portada).build())
    sesion.setPlaybackState(PlaybackState.Builder()
      .setActions(PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or
        PlaybackState.ACTION_SKIP_TO_NEXT or PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SEEK_TO)
      .setState(if (suena) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED, s.optLong("en"), if (suena) 1f else 0f).build())
    getSystemService(NotificationManager::class.java).notify(1, aviso())
  }

  private fun baja(url: String) = thread {
    val b = runCatching { URL(url).openStream().use(BitmapFactory::decodeStream) }.getOrNull() ?: return@thread
    hilo.post { if (portadaDe == url) { portada = b; pinta(Puente.ultimo) } }
  }

  private fun aviso(): Notification {
    val s = Puente.ultimo
    return Notification.Builder(this, "musica")
      .setSmallIcon(Icon.createWithResource(this, android.R.drawable.ic_media_play))
      .setContentTitle(s.optString("titulo")).setContentText(s.optString("artista")).setLargeIcon(portada)
      .setContentIntent(PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE))
      .setStyle(Notification.MediaStyle().setMediaSession(sesion.sessionToken))
      .setVisibility(Notification.VISIBILITY_PUBLIC).setOngoing(s.optBoolean("suena")).build()
  }
}
