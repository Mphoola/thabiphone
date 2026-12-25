package com.thabiphone.home;

import android.content.Context;
import android.content.SharedPreferences;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** The apps that the person keeps on the desktop and in the dock, in their order. */
final class Kept {
    static final String DESKTOP = "desktop", DOCK = "dock";

    private static final String STORE = "com.android.vending", YOUTUBE = "com.google.android.youtube",
            CHROME = "com.android.chrome", SETTINGS = "com.android.settings";

    private final SharedPreferences file;

    Kept(Context context) {
        file = context.getSharedPreferences("kept", Context.MODE_PRIVATE);
    }

    static boolean isPlace(String place) {
        return DESKTOP.equals(place) || DOCK.equals(place);
    }

    /** What a new phone begins with stays until the person changes it. */
    List<String> in(String place) {
        String names = file.getString(place, null);
        if (names == null) {
            return DOCK.equals(place)
                    ? List.of(STORE, YOUTUBE, CHROME, SETTINGS)
                    : List.of(STORE, CHROME, YOUTUBE);
        }
        return names.isEmpty() ? List.of() : Arrays.asList(names.split(" "));
    }

    synchronized void set(String place, String app, boolean kept) {
        List<String> names = new ArrayList<>(in(place));
        names.remove(app);
        if (kept) names.add(app);
        file.edit().putString(place, String.join(" ", names)).commit();
    }

    /** Only the order changes: an app that is not kept there stays away, and none gets lost. */
    synchronized void arrange(String place, List<String> order) {
        List<String> before = in(place), names = new ArrayList<>(order);
        names.retainAll(before);
        for (String name : before) if (!names.contains(name)) names.add(name);
        file.edit().putString(place, String.join(" ", names)).commit();
    }

    void listen(SharedPreferences.OnSharedPreferenceChangeListener listener) {
        file.registerOnSharedPreferenceChangeListener(listener);
    }

    void leave(SharedPreferences.OnSharedPreferenceChangeListener listener) {
        file.unregisterOnSharedPreferenceChangeListener(listener);
    }
}
