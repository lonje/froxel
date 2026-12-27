package com.lonje.froxel;

import android.app.Activity;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.util.AtomicFile;
import android.util.Log;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import org.json.JSONObject;

/**
 * Return a user-selected document to the NativeActivity. The system picker grants
 * access to a content URI, not a filesystem path. Copy its stream to Froxel's
 * private storage, publish a small result only after the copy, then close.
 * Never modify the provider's document or ask for broad storage permissions.
 */
public final class VoxPickerActivity extends Activity {
    private static final int PICK_VOX = 1;
    private static final long MAX_BYTES = 128L * 1024 * 1024;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) return; // Android will deliver the outstanding result.
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        pick.addCategory(Intent.CATEGORY_OPENABLE);
        // MagicaVoxel files do not have a universally registered MIME type.
        pick.setType("*/*");
        pick.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            startActivityForResult(pick, PICK_VOX);
        } catch (RuntimeException e) {
            complete(null, "No Android file picker is available.");
            finish();
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != PICK_VOX) return;
        Uri uri = (result == RESULT_OK && data != null) ? data.getData() : null;
        if (uri == null) {
            complete(null, null);
            finish();
            return;
        }
        // Providers can be remote or slow: don't block Android's UI thread.
        new Thread(() -> {
            try {
                String name = displayName(uri);
                copyVox(uri, name);
                complete(name, null);
            } catch (Exception e) {
                Log.w("Froxel", "Could not import the selected VOX", e);
                complete(null, "Could not read the selected VOX file: " + e.getMessage());
            } finally {
                runOnUiThread(this::finish);
            }
        }, "Froxel document import").start();
    }

    private File folder() {
        return new File(getFilesDir(), "vox-picker");
    }

    private String displayName(Uri uri) {
        try (Cursor cursor = getContentResolver().query(uri,
                new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) {
                String name = cursor.getString(0);
                if (name != null && !name.trim().isEmpty()) return name;
            }
        } catch (RuntimeException e) {
            // Some document providers do not expose the optional name field.
            // The Rust loader still validates the file contents.
            Log.w("Froxel", "The document provider has no display name", e);
        }
        return "Model.vox";
    }

    private void copyVox(Uri uri, String name) throws IOException {
        if (!name.toLowerCase(Locale.ROOT).endsWith(".vox")) {
            throw new IOException("Choose a .vox file.");
        }
        File dir = folder();
        if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException("Could not create import folder.");
        File target = new File(dir, "selected.vox");
        File temp = File.createTempFile("selected-", ".part", dir);
        try {
            try (InputStream input = getContentResolver().openInputStream(uri);
                    FileOutputStream out = new FileOutputStream(temp)) {
                if (input == null) throw new IOException("The file provider returned no data.");
                byte[] buffer = new byte[64 * 1024];
                long total = 0;
                for (int n; (n = input.read(buffer)) != -1;) {
                    total += n;
                    if (total > MAX_BYTES) throw new IOException("VOX file exceeds 128 MiB.");
                    out.write(buffer, 0, n);
                }
                out.getFD().sync();
            }
            if (!temp.renameTo(target)) throw new IOException("Could not finish copying the file.");
        } finally {
            temp.delete();
        }
    }

    private void complete(String name, String error) {
        File dir = folder();
        if (!dir.isDirectory() && !dir.mkdirs()) {
            Log.e("Froxel", "Could not create import result folder");
            return;
        }
        AtomicFile result = new AtomicFile(new File(dir, "result.json"));
        FileOutputStream out = null;
        try {
            JSONObject value = new JSONObject();
            if (name != null) value.put("name", name);
            else if (error != null) value.put("error", error);
            else value.put("cancelled", true);
            out = result.startWrite();
            out.write(value.toString().getBytes(StandardCharsets.UTF_8));
            result.finishWrite(out);
        } catch (Exception e) {
            if (out != null) result.failWrite(out);
            Log.e("Froxel", "Could not return the import result", e);
        }
    }
}
