package com.thabiphone.home;

import android.content.ComponentName;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.pm.LauncherActivityInfo;
import android.content.pm.LauncherApps;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.net.ConnectivityManager;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.os.Process;
import android.util.Base64;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Tells ThabiPhone which apps can be opened, with their icons, and where the person keeps them. The
 * manifest lets nobody else ask or change that, except Android itself.
 */
public final class Apps extends ContentProvider {
    private static final int ICON = 96;
    private static final String WALLPAPER = "wallpaper", NETWORK = "network", OPEN = "open", NOTES = "notes";

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public synchronized ParcelFileDescriptor openFile(Uri address, String mode) throws FileNotFoundException {
        boolean wallpaper = WALLPAPER.equals(address.getLastPathSegment());
        if (wallpaper && !"r".equals(mode)) {
            File picture = new Wallpaper(getContext()).waiting();
            return ParcelFileDescriptor.open(picture, ParcelFileDescriptor.parseMode("wt"));
        }
        if (NOTES.equals(address.getLastPathSegment())) {
            if (!"r".equals(mode)) throw new FileNotFoundException(address.toString());
            return piped(address, Notes.take().toString());
        }
        try {
            // The reader keeps the file that it has, also when the next answer replaces it.
            File next = File.createTempFile("answer", null, getContext().getCacheDir());
            Files.write(next.toPath(), wallpaper
                    ? new Wallpaper(getContext()).copy()
                    : (NETWORK.equals(address.getLastPathSegment()) ? network() : list().toString())
                            .getBytes(StandardCharsets.UTF_8));
            ParcelFileDescriptor file = ParcelFileDescriptor.open(next, ParcelFileDescriptor.MODE_READ_ONLY);
            next.delete();
            return file;
        } catch (IOException | JSONException problem) {
            throw new FileNotFoundException(problem.toString());
        }
    }

    /** Goes to the reader without a file in between, so nothing of it stays. */
    private ParcelFileDescriptor piped(Uri address, String text) throws FileNotFoundException {
        return openPipeHelper(address, getType(address), null, text, (pipe, from, type, options, all) -> {
            try {
                new FileOutputStream(pipe.getFileDescriptor()).write(all.getBytes(StandardCharsets.UTF_8));
            } catch (IOException gone) {
                // The reader has left.
            }
        });
    }

    private String network() {
        boolean online = getContext().getSystemService(ConnectivityManager.class).getActiveNetwork() != null;
        return online ? "online" : "offline";
    }

    private JSONArray list() throws JSONException {
        Kept kept = new Kept(getContext());
        List<String> desktop = kept.in(Kept.DESKTOP), dock = kept.in(Kept.DOCK);
        JSONArray list = new JSONArray();
        for (LauncherActivityInfo app : getContext().getSystemService(LauncherApps.class)
                .getActivityList(null, Process.myUserHandle())) {
            String name = app.getComponentName().getPackageName();
            list.put(new JSONObject()
                    .put("package", name)
                    .put("desktop", desktop.contains(name))
                    .put("dock", dock.contains(name) ? dock.indexOf(name) : JSONObject.NULL)
                    .put("activity", app.getComponentName().getClassName())
                    .put("name", app.getLabel().toString())
                    .put("icon", "data:image/png;base64," + picture(app.getIcon(0))));
        }
        return list;
    }

    private static String picture(Drawable icon) {
        Bitmap bitmap = Bitmap.createBitmap(ICON, ICON, Bitmap.Config.ARGB_8888);
        icon.setBounds(0, 0, ICON, ICON);
        icon.draw(new Canvas(bitmap));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        bitmap.compress(Bitmap.CompressFormat.PNG, 100, bytes);
        return Base64.encodeToString(bytes.toByteArray(), Base64.NO_WRAP);
    }

    @Override
    public String getType(Uri address) {
        return "application/json";
    }

    @Override
    public Cursor query(Uri address, String[] columns, String where, String[] values, String order) {
        return null;
    }

    @Override
    public Uri insert(Uri address, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri address, String where, String[] values) {
        return 0;
    }

    /**
     * Such as /dock/org.app, with whether the app is kept there, or /dock with all names in their
     * order. Or /wallpaper with the choice, where a picture has been written to the same address before.
     * Or /open with the app, and with the edges of its window if it had one.
     * Or /notes with the apps whose notifications the person wants on the computer.
     */
    @Override
    public int update(Uri address, ContentValues values, String where, String[] arguments) {
        List<String> parts = address.getPathSegments();
        if (parts.equals(List.of(WALLPAPER))) {
            try {
                new Wallpaper(getContext()).set(values.getAsString("choice"));
            } catch (IOException problem) {
                throw new IllegalArgumentException("Android cannot read this picture", problem);
            }
            return 1;
        }
        if (parts.equals(List.of(OPEN))) {
            String edges = values.getAsString("bounds");
            Rect place = edges == null ? null : Rect.unflattenFromString(edges.replace(',', ' '));
            Opening.open(getContext(), ComponentName.unflattenFromString(values.getAsString("app")), place);
            return 1;
        }
        if (parts.equals(List.of(NOTES))) {
            Notes.choose(getContext(), values.getAsString("apps"));
            return 1;
        }
        String order = values.getAsString("order");
        if (parts.size() == 1 && Kept.isPlace(parts.get(0)) && order != null) {
            new Kept(getContext()).arrange(parts.get(0), List.of(order.split(",")));
            return 1;
        }
        Boolean keep = values.getAsBoolean("kept");
        if (parts.size() != 2 || !Kept.isPlace(parts.get(0)) || keep == null) {
            throw new IllegalArgumentException(address.toString());
        }
        new Kept(getContext()).set(parts.get(0), parts.get(1), keep);
        return 1;
    }
}
