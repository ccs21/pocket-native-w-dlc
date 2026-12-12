package io.github.pocketnative;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.res.AssetFileDescriptor;
import android.graphics.Color;
import android.os.Bundle;
import android.view.Gravity;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

/**
 * A single-game APK's start: the game the kit packed into the APK, played at
 * once, with no launcher. Everything stays in the app's own storage.
 *
 * The APK carries the game under assets/game: game.3ds stored uncompressed,
 * which the engine reads where it is in the APK through a ROM window file
 * (engine/fs/src/lib.rs, rom_window), and the small rest (sysdata/, dlc/,
 * vertex/) copied out to files/game once for each install or update, with
 * the game's profile under assets/titles. The game's code is lib/arm64-v8a/
 * libgame.so, which Android unpacks into the app's library folder.
 */
public final class SingleGame extends Activity {
    private TextView status;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setGravity(Gravity.CENTER);
        layout.setBackgroundColor(Color.BLACK);
        int pad = (int) (24 * getResources().getDisplayMetrics().density);
        layout.setPadding(pad, pad, pad, pad);
        ProgressBar spinner = new ProgressBar(this);
        status = new TextView(this);
        status.setTextColor(Color.WHITE);
        status.setGravity(Gravity.CENTER);
        status.setPadding(0, pad / 2, 0, 0);
        layout.addView(spinner);
        layout.addView(status);
        setContentView(layout);

        final File game = new File(getFilesDir(), "game");
        // Reset: the game before is still ending in its process, which a
        // game started now would land in and end with, so it waits for it
        if (isReady(game) && getIntent().getBooleanExtra("again", false)) {
            new Thread(new Runnable() {
                @Override
                public void run() {
                    for (int tries = 0; tries < 60 && gameProcess() != 0; tries++) {
                        try {
                            Thread.sleep(50);
                        } catch (InterruptedException ignored) {
                            return;
                        }
                    }
                    runOnUiThread(new Runnable() {
                        @Override
                        public void run() {
                            play(game);
                        }
                    });
                }
            }).start();
            return;
        }
        if (isReady(game)) {
            play(game);
            return;
        }
        status.setText(korean() ? "처음 실행 준비 중…" : "Getting the game ready…");
        new Thread(new Runnable() {
            @Override
            public void run() {
                String failed = null;
                try {
                    unpack(game);
                } catch (IOException error) {
                    failed = error.toString();
                }
                final String problem = failed;
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        if (problem == null) {
                            play(game);
                        } else {
                            status.setText((korean() ? "게임을 준비하지 못했습니다.\n" : "Could not get the game ready.\n") + problem);
                        }
                    }
                });
            }
        }, "unpack").start();
    }

    private static boolean korean() {
        return "ko".equals(Locale.getDefault().getLanguage());
    }

    private SharedPreferences prefs() {
        return getSharedPreferences("single", MODE_PRIVATE);
    }

    /** this install's stamp: a new one after each update, which unpacks again. */
    private String stamp() {
        try {
            PackageInfo info = getPackageManager().getPackageInfo(getPackageName(), 0);
            return info.getLongVersionCode() + "-" + info.lastUpdateTime;
        } catch (Exception error) {
            return "unknown";
        }
    }

    private boolean isReady(File game) {
        return stamp().equals(prefs().getString("unpacked", "")) && new File(game, "sysdata").isDirectory();
    }

    /** the APK's game files out in the app's storage, its saves left as they are. */
    private void unpack(File game) throws IOException {
        game.mkdirs();
        for (String part : new String[] {"sysdata", "dlc", "vertex"}) {
            deleteAll(new File(game, part));
        }
        String[] inside = getAssets().list("game");
        if (inside != null) {
            for (String name : inside) {
                if (!name.equals("game.3ds")) {
                    copyAssets("game/" + name, new File(game, name));
                }
            }
        }
        File titles = new File(getFilesDir(), "titles");
        deleteAll(titles);
        copyAssets("titles", titles);
        prefs().edit().putString("unpacked", stamp()).commit();
    }

    /** the asset at path, a folder with all in it or a file, copied to to. */
    private void copyAssets(String path, File to) throws IOException {
        String[] inside = getAssets().list(path);
        if (inside != null && inside.length > 0) {
            to.mkdirs();
            for (String name : inside) {
                copyAssets(path + "/" + name, new File(to, name));
            }
            return;
        }
        File part = new File(to.getPath() + ".part");
        try (InputStream in = getAssets().open(path); OutputStream out = new FileOutputStream(part)) {
            byte[] buffer = new byte[1 << 16];
            int read;
            while ((read = in.read(buffer)) > 0) {
                out.write(buffer, 0, read);
            }
        } catch (IOException error) {
            // an empty folder reads as a file that can't be opened
            part.delete();
            if (getAssets().list(path) != null) {
                to.mkdirs();
                return;
            }
            throw error;
        }
        if (!part.renameTo(to)) {
            throw new IOException("could not write " + to);
        }
    }

    private static void deleteAll(File file) {
        File[] inside = file.listFiles();
        if (inside != null) {
            for (File each : inside) {
                deleteAll(each);
            }
        }
        file.delete();
    }

    /**
     * game.3ds as a window on the APK, written at each start: an update
     * moves the APK and the game in it.
     */
    private void writeWindow(File game) throws IOException {
        try (AssetFileDescriptor asset = getAssets().openFd("game/game.3ds")) {
            String text = "PNROMWINDOW\nfile=" + getPackageCodePath() + "\noffset=" + asset.getStartOffset() + "\nsize=" + asset.getLength() + "\n";
            File window = new File(game, "game.3ds");
            File part = new File(game, "game.3ds.part");
            try (FileOutputStream out = new FileOutputStream(part)) {
                out.write(text.getBytes(StandardCharsets.UTF_8));
            }
            if (!part.renameTo(window)) {
                throw new IOException("could not write " + window);
            }
        }
    }

    /** the game's own process, its id, or 0 when it has ended. */
    private int gameProcess() {
        String process = getPackageName() + ":game";
        java.util.List<ActivityManager.RunningAppProcessInfo> running = getSystemService(ActivityManager.class).getRunningAppProcesses();
        if (running != null) {
            for (ActivityManager.RunningAppProcessInfo info : running) {
                if (process.equals(info.processName)) {
                    return info.pid;
                }
            }
        }
        return 0;
    }

    private void play(File game) {
        try {
            writeWindow(game);
        } catch (IOException error) {
            status.setText((korean() ? "게임 파일을 열지 못했습니다.\n" : "Could not open the game.\n") + error);
            return;
        }
        String code = getApplicationInfo().nativeLibraryDir + "/libgame.so";
        // the game's log where a PC reaches it over USB:
        // Android/data/<package>/files/logs
        File external = getExternalFilesDir(null);
        Intent intent = new Intent(this, Game.class);
        if (external != null) {
            intent.putExtra("logs", new File(external, "logs").getAbsolutePath());
        }
        startActivity(intent
                .putExtra("game", game.getAbsolutePath())
                .putExtra("code", code)
                .putExtra("single", true)
                .putExtra("orientation", getSharedPreferences("single", MODE_PRIVATE).getString("orientation", "auto")));
        finish();
    }
}
