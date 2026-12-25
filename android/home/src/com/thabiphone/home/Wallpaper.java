package com.thabiphone.home;

import android.app.WallpaperManager;
import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.ImageDecoder;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.util.Size;
import android.view.WindowManager;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Set;

/**
 * What lies behind the icons. It is Android's own wallpaper, which any app may change. The lake lies
 * over it as long as the person has not chosen anything else, as on a new phone.
 */
final class Wallpaper {
    /** The lake follows the hour. The other names are those of its lights. */
    static final String AUTO = "auto";
    private static final String ANDROID = "android", PICTURE = "picture";
    private static final Set<String> LAKES = Set.of(AUTO, "dawn", "day", "dusk", "night");
    private static final String CHOICE = "choice", KNOWN = "known";

    private final Context context;
    private final WallpaperManager manager;
    private final SharedPreferences file;

    Wallpaper(Context context) {
        this.context = context;
        manager = WallpaperManager.getInstance(context);
        file = context.getSharedPreferences("wallpaper", Context.MODE_PRIVATE);
    }

    /** The light of the lake, or null when Android's own wallpaper shows. */
    synchronized String lake() {
        String choice = file.getString(CHOICE, null);
        if (choice == null) return choose(AUTO);
        if (ANDROID.equals(choice)) return null;
        // Android gives every new wallpaper another number, so the person has set one since.
        return file.getInt(KNOWN, 0) == number() ? choice : choose(ANDROID);
    }

    /** Different for every wallpaper. */
    synchronized String name() {
        String light = lake();
        return light == null ? ANDROID + number() : light;
    }

    /**
     * What ThabiPhone shows while Android starts: the name of a light, or a picture as Android shows
     * it. Nothing for a wallpaper that moves.
     */
    byte[] copy() {
        String light = lake();
        if (light != null) return light.getBytes(StandardCharsets.UTF_8);
        if (manager.getWallpaperInfo() != null) return new byte[0];
        Drawable whole = manager.getDrawable();
        manager.forgetLoadedWallpaper();
        if (whole == null) return new byte[0];
        Rect screen = screen();
        int width = whole.getIntrinsicWidth(), height = whole.getIntrinsicHeight();
        float scale = Math.max((float) screen.width() / width, (float) screen.height() / height);
        width = Math.round(width * scale);
        height = Math.round(height * scale);
        int left = (screen.width() - width) / 2, top = (screen.height() - height) / 2;
        Bitmap picture = Bitmap.createBitmap(screen.width(), screen.height(), Bitmap.Config.ARGB_8888);
        whole.setBounds(left, top, left + width, top + height);
        whole.draw(new Canvas(picture));
        return jpeg(picture);
    }

    private Rect screen() {
        return context.getSystemService(WindowManager.class).getMaximumWindowMetrics().getBounds();
    }

    private static byte[] jpeg(Bitmap picture) {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        picture.compress(Bitmap.CompressFormat.JPEG, 92, bytes);
        return bytes.toByteArray();
    }

    private String choose(String choice) {
        file.edit().putString(CHOICE, choice).putInt(KNOWN, number()).commit();
        return ANDROID.equals(choice) ? null : choice;
    }

    private int number() {
        return manager.getWallpaperId(WallpaperManager.FLAG_SYSTEM);
    }

    synchronized void set(String choice) throws IOException {
        if (PICTURE.equals(choice)) {
            setPicture();
            choose(ANDROID);
        } else if (LAKES.contains(choice)) {
            choose(choice);
        } else {
            throw new IllegalArgumentException(choice);
        }
    }

    /** Where a picture waits until it is complete. */
    File waiting() {
        return new File(context.getCacheDir(), "wallpaper");
    }

    /** Fills the screen without distortion. The new file has no place or date of the old one. */
    private void setPicture() throws IOException {
        File picture = waiting();
        try {
            Rect screen = screen();
            Bitmap whole = ImageDecoder.decodeBitmap(ImageDecoder.createSource(picture), (decoder, info, source) -> {
                Size size = info.getSize();
                float scale = Math.max(
                        (float) screen.width() / size.getWidth(), (float) screen.height() / size.getHeight());
                int width = Math.max(screen.width(), Math.round(size.getWidth() * scale));
                int height = Math.max(screen.height(), Math.round(size.getHeight() * scale));
                decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                decoder.setTargetSize(width, height);
                int left = (width - screen.width()) / 2, top = (height - screen.height()) / 2;
                decoder.setCrop(new Rect(left, top, left + screen.width(), top + screen.height()));
            });
            manager.setStream(new ByteArrayInputStream(jpeg(whole)), null, true, WallpaperManager.FLAG_SYSTEM);
        } finally {
            picture.delete();
        }
    }

    void listen(SharedPreferences.OnSharedPreferenceChangeListener listener) {
        file.registerOnSharedPreferenceChangeListener(listener);
    }

    void leave(SharedPreferences.OnSharedPreferenceChangeListener listener) {
        file.unregisterOnSharedPreferenceChangeListener(listener);
    }
}
