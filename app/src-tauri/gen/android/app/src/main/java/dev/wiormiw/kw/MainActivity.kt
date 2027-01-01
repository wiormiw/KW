package dev.wiormiw.kw

import android.os.Bundle
import android.os.SystemClock
import android.view.View
import android.view.ViewTreeObserver
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.annotation.Keep
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  @Volatile private var drawn = false
  @Volatile private var bars = "0 0"

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // The splash stays until the notes are there, not a white page. Never longer than 3 seconds.
    val content = findViewById<View>(android.R.id.content)
    val start = SystemClock.uptimeMillis()
    content.viewTreeObserver.addOnPreDrawListener(object : ViewTreeObserver.OnPreDrawListener {
      override fun onPreDraw(): Boolean {
        val show = drawn || SystemClock.uptimeMillis() - start > 3000
        if (show) content.viewTreeObserver.removeOnPreDrawListener(this) else content.postInvalidateDelayed(16)
        return show
      }
    })
  }

  override fun onWebViewCreate(webView: WebView) {
    webView.addJavascriptInterface(Page(webView), "KwAndroid")
    // Many web views report no space for the gesture bar or the keyboard, so the page gets both from here.
    ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { view, insets ->
      val system = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      val density = resources.displayMetrics.density
      findViewById<View>(android.R.id.content).setPadding(system.left, 0, system.right, keyboard)
      bars = "${system.top / density} ${if (keyboard > 0) 0f else system.bottom / density}"
      webView.evaluateJavascript("window.kwBars?.()", null)
      ViewCompat.onApplyWindowInsets(view, insets)
    }
  }

  /** What the page can call. Only KW's own page runs in this web view. */
  @Keep
  inner class Page(private val webView: WebView) {
    @Keep @JavascriptInterface fun bars(): String = bars

    @Keep @JavascriptInterface fun drawn() = runOnUiThread {
      webView.postVisualStateCallback(0, object : WebView.VisualStateCallback() {
        override fun onComplete(requestId: Long) { drawn = true }
      })
    }

    /** The clock and the battery must be readable on the theme of KW, which can differ from the system. */
    @Keep @JavascriptInterface fun dark(dark: Boolean) = runOnUiThread {
      WindowCompat.getInsetsController(window, window.decorView).run {
        isAppearanceLightStatusBars = !dark
        isAppearanceLightNavigationBars = !dark
      }
    }
  }
}
