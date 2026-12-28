package com.anjing.azeroth.roguelike;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import androidx.documentfile.provider.DocumentFile;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.util.HashSet;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

// SAF only grants content:// streams. The MPQ reader needs seekable, named
// files. Import *once*, offline, without requesting broad storage access.
public final class InstallActivity extends Activity {
    static { System.loadLibrary("warcraft_survivors_mobile"); }
    static native boolean validData(String path);

    private static final int PICK = 42;
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private TextView status;
    private Button choose, retry;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout layout = new LinearLayout(this);
        layout.setGravity(Gravity.CENTER);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setPadding(36, 12, 36, 12);
        status = new TextView(this);
        status.setGravity(Gravity.CENTER);
        status.setTextSize(16);
        layout.addView(status);
        choose = new Button(this);
        choose.setText("选择并导入 Data 文件夹");
        choose.setOnClickListener(v -> startActivityForResult(
            new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), PICK));
        layout.addView(choose);
        retry = new Button(this);
        retry.setText("重新检查");
        retry.setOnClickListener(v -> check(null));
        layout.addView(retry);
        setContentView(layout);
        check(null);
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == PICK && result == RESULT_OK && data != null && data.getData() != null)
            check(data.getData());
    }

    @Override protected void onDestroy() {
        worker.shutdownNow();
        super.onDestroy();
    }

    private void check(Uri uri) {
        choose.setEnabled(false);
        retry.setEnabled(false);
        status.setText(uri == null ? "正在检查本机游戏文件…" : "正在导入，请保持应用打开…");
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        worker.execute(() -> {
            try {
                File root = getExternalFilesDir(null);
                if (root == null) throw new IOException("应用存储目录不可用。");
                File data = new File(root, "Data");
                if (uri != null) importTree(root, uri);
                boolean imported = !validData(data.getAbsolutePath());
                if (imported) {
                    data = new File(root, "Imported/Data");
                    if (!validData(data.getAbsolutePath()))
                        throw new IOException("未找到可用的 WoW 1.12.1（5875）游戏文件。");
                }
                runOnUiThread(() -> {
                    if (isDestroyed() || isFinishing()) return;
                    startActivity(new Intent(this, SurvivorsActivity.class)
                        .putExtra("imported", imported));
                    finish();
                });
            } catch (IOException | RuntimeException error) {
                runOnUiThread(() -> {
                    if (isDestroyed() || isFinishing()) return;
                    getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                    status.setText(error.getMessage() + "\n将 Data 放入 Android/data/" +
                        getPackageName() + "/files/，或选择 Data 目录。\n" +
                        "导入会在本机复制一份 MPQ，请预留足够空间。");
                    choose.setEnabled(true);
                    retry.setEnabled(true);
                });
            }
        });
    }

    private void importTree(File root, Uri uri) throws IOException {
        DocumentFile tree = DocumentFile.fromTreeUri(this, uri);
        if (tree == null || !tree.canRead()) throw new IOException("无法读取所选目录。");
        DocumentFile data = tree.findFile("Data");
        if (data == null || !data.isDirectory()) data = tree;
        File imported = new File(root, "Imported");
        if (!imported.isDirectory() && !imported.mkdir()) throw new IOException("无法创建导入目录。");
        File dest = new File(imported, "Data");
        if (validData(dest.getAbsolutePath())) return;
        File stage = Files.createTempDirectory(imported.toPath(), "pending-").toFile();
        try {
            HashSet<String> names = new HashSet<>();
            byte[] buffer = new byte[256 * 1024];
            for (DocumentFile file : data.listFiles()) {
                String name = file.getName();
                // Provider display names are untrusted, never relative paths.
                if (!file.isFile() || name == null || name.contains("/") || name.contains("\\")
                    || name.indexOf(0) >= 0 || !name.matches("(?i).+\\.(mpq|ttf)"))
                    continue;
                if (!names.add(name.toLowerCase(Locale.ROOT))) throw new IOException("存在重名文件。");
                runOnUiThread(() -> status.setText("正在导入 " + name + "…"));
                File out = new File(stage, name);
                try (InputStream in = getContentResolver().openInputStream(file.getUri());
                     FileOutputStream stream = new FileOutputStream(out)) {
                    if (in == null) throw new IOException("无法读取 " + name);
                    int count;
                    while ((count = in.read(buffer)) != -1) {
                        if (Thread.currentThread().isInterrupted()) throw new IOException("已取消。");
                        stream.write(buffer, 0, count);
                    }
                    stream.getFD().sync();
                }
                long size = file.length();
                if (size > 0 && size != out.length()) throw new IOException("文件不完整 " + name);
            }
            if (!validData(stage.getAbsolutePath()))
                throw new IOException("目录校验失败，请检查 1.12.1（5875）MPQ 是否完整。");
            // The player's files/Data and the SAF source are always read-only.
            File old = new File(imported, "previous-" + System.currentTimeMillis());
            boolean backup = dest.exists();
            if (backup) Files.move(dest.toPath(), old.toPath());
            try {
                Files.move(stage.toPath(), dest.toPath());
            } catch (IOException failure) {
                if (backup) Files.move(old.toPath(), dest.toPath());
                throw failure;
            }
        } finally {
            File[] pending = stage.listFiles();
            if (pending != null) for (File file : pending) Files.deleteIfExists(file.toPath());
            Files.deleteIfExists(stage.toPath());
        }
    }
}
