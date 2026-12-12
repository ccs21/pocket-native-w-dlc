package io.github.pocketnative;

import android.app.Activity;
import android.app.Presentation;
import android.content.Context;
import android.hardware.display.DisplayManager;
import android.util.Log;
import android.view.Display;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;

/**
 * One of the 3DS's screens on the handheld's second display, the bottom one
 * on the RG DS: a Presentation holding a SurfaceView, whose surface the
 * renderer draws into and whose touches go to the 3DS's touch screen. The
 * native methods are registered by frontend/src/android.rs.
 */
public final class SecondScreen implements SurfaceHolder.Callback, View.OnTouchListener {
    static native void surfaceReady(Surface surface);

    static native void surfaceGone();

    static native void touched(boolean pressed, float x, float y, int width, int height);

    /** kept so that it is not collected while it shows. */
    private static Presentation shown;

    /**
     * shows the screen on the first display that is not the activity's, from
     * the activity's own thread, and says whether there was such a display.
     */
    public static boolean show(final Activity activity) {
        DisplayManager displays = (DisplayManager) activity.getSystemService(Context.DISPLAY_SERVICE);
        int own = activity.getWindowManager().getDefaultDisplay().getDisplayId();
        Display other = null;
        for (Display display : displays.getDisplays()) {
            if (display.getDisplayId() != own) {
                other = display;
                break;
            }
        }
        if (other == null) {
            return false;
        }
        final Display target = other;
        Log.i("PocketNative", "second screen on display " + target.getDisplayId() + ", " + target.getName());
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                // a dark theme: what the surface does not cover is black, not white
                Presentation presentation = new Presentation(activity, target,
                        android.R.style.Theme_Black_NoTitleBar_Fullscreen);
                SurfaceView view = new SurfaceView(presentation.getContext());
                SecondScreen screen = new SecondScreen();
                view.getHolder().addCallback(screen);
                view.setOnTouchListener(screen);
                presentation.setContentView(view);
                presentation.setCancelable(false);
                Window window = presentation.getWindow();
                if (window != null) {
                    // touchable, but never taking the buttons from the game
                    window.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                            | WindowManager.LayoutParams.FLAG_FULLSCREEN
                            | WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                    window.getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
                    window.setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(0xff000000));
                    // the whole display, the system bars' place too: a
                    // window keeps out of it by itself, which left a white
                    // strip that does not answer touches at its bottom
                    WindowManager.LayoutParams layout = window.getAttributes();
                    layout.setFitInsetsTypes(0);
                    layout.setFitInsetsSides(0);
                    layout.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
                    layout.width = WindowManager.LayoutParams.MATCH_PARENT;
                    layout.height = WindowManager.LayoutParams.MATCH_PARENT;
                    window.setAttributes(layout);
                }
                try {
                    presentation.show();
                    shown = presentation;
                    // the second display's own bars too, its gesture line at
                    // the bottom among them, as Game hides the first's: the
                    // flags above alone leave it on Android 11 and later
                    if (window != null) {
                        window.setDecorFitsSystemWindows(false);
                        android.view.WindowInsetsController bars = window.getInsetsController();
                        if (bars != null) {
                            bars.hide(android.view.WindowInsets.Type.systemBars());
                            bars.setSystemBarsBehavior(android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                        }
                    }
                } catch (WindowManager.InvalidDisplayException error) {
                    Log.w("PocketNative", "could not show the second screen", error);
                }
            }
        });
        return true;
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        surfaceReady(holder.getSurface());
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        surfaceGone();
    }

    @Override
    public boolean onTouch(View view, MotionEvent event) {
        int action = event.getActionMasked();
        boolean pressed = action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_MOVE
                || action == MotionEvent.ACTION_POINTER_DOWN;
        touched(pressed, event.getX(), event.getY(), view.getWidth(), view.getHeight());
        return true;
    }
}
