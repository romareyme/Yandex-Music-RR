package io.github.spolzermod.yamusicrs;

import android.app.Activity;
import android.app.NativeActivity;
import android.content.ComponentName;
import android.content.Intent;
import android.os.Bundle;
import android.widget.ProgressBar;

// This short-lived activity runs outside the expired Slint runtime.
public final class RecoveryActivity extends Activity {
    private final Runnable restart = () -> {
        if (isFinishing() || isDestroyed()) return;
        Intent launch = Intent.makeRestartActivityTask(new ComponentName(this, NativeActivity.class));
        startActivity(launch);
        finish();
    };

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        setContentView(new ProgressBar(this), new android.widget.FrameLayout.LayoutParams(
                android.view.ViewGroup.LayoutParams.WRAP_CONTENT,
                android.view.ViewGroup.LayoutParams.WRAP_CONTENT, android.view.Gravity.CENTER));
    }

    @Override protected void onResume() {
        super.onResume();
        getWindow().getDecorView().postDelayed(restart, 350);
    }

    @Override protected void onPause() {
        getWindow().getDecorView().removeCallbacks(restart);
        super.onPause();
    }
}
