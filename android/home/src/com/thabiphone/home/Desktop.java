package com.thabiphone.home;

import android.app.Activity;
import android.app.WallpaperManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.SharedPreferences;
import android.content.pm.LauncherActivityInfo;
import android.content.pm.LauncherApps;
import android.graphics.drawable.GradientDrawable;
import android.media.AudioManager;
import android.media.AudioPlaybackConfiguration;
import android.net.ConnectivityManager;
import android.net.Network;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.os.UserHandle;
import android.util.EventLog;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.FrameLayout;
import java.time.Duration;
import java.time.LocalDateTime;
import java.time.temporal.ChronoUnit;
import java.util.ArrayList;
import java.util.List;

/** The home screen of a ThabiPhone desktop. Every app opens in a window of its own. */
public final class Desktop extends Activity {
    /** Also in ThabiPhone's closing.rs. No event of Android has these numbers. */
    private static final int WALLPAPER_CHANGED = 7411401, NETWORK_CHANGED = 7411402, SOUND_CHANGED = 7411403;

    private final Handler clock = new Handler(Looper.getMainLooper());
    private final Runnable hourly = this::followTheHour;
    private final SharedPreferences.OnSharedPreferenceChangeListener keeping = (file, place) -> showApps();
    private final SharedPreferences.OnSharedPreferenceChangeListener choosing = (file, name) -> showWallpaper();
    private final WallpaperManager.OnColorsChangedListener colours = (found, which) -> showWallpaper();
    /** Colours can stay the same with another wallpaper, so this tells it too. */
    private final BroadcastReceiver changed = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            showWallpaper();
        }
    };
    /** ThabiPhone's bar shows whether there is a connection. */
    private final ConnectivityManager.NetworkCallback connection = new ConnectivityManager.NetworkCallback() {
        @Override
        public void onAvailable(Network network) {
            EventLog.writeEvent(NETWORK_CHANGED, "online");
        }

        @Override
        public void onLost(Network network) {
            EventLog.writeEvent(NETWORK_CHANGED, "offline");
        }
    };
    /** ThabiPhone never slows down or pauses an app that plays. Android names only those. */
    private final AudioManager.AudioPlaybackCallback sound = new AudioManager.AudioPlaybackCallback() {
        private boolean playing;

        @Override
        public void onPlaybackConfigChanged(List<AudioPlaybackConfiguration> players) {
            if (playing == !players.isEmpty()) return;
            playing = !playing;
            EventLog.writeEvent(SOUND_CHANGED, playing ? "playing" : "quiet");
        }
    };
    private LauncherApps apps;
    private Kept kept;
    private Wallpaper wallpaper;
    private Lake lake;
    private View shade;
    private Icons icons;
    private String shown;

    private final LauncherApps.Callback changes = new LauncherApps.Callback() {
        @Override
        public void onPackageRemoved(String name, UserHandle user) {
            showApps();
        }

        @Override
        public void onPackageAdded(String name, UserHandle user) {
            showApps();
        }

        @Override
        public void onPackageChanged(String name, UserHandle user) {
            showApps();
        }

        @Override
        public void onPackagesAvailable(String[] names, UserHandle user, boolean replacing) {
            showApps();
        }

        @Override
        public void onPackagesUnavailable(String[] names, UserHandle user, boolean replacing) {
            showApps();
        }
    };

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        apps = getSystemService(LauncherApps.class);
        kept = new Kept(this);
        wallpaper = new Wallpaper(this);
        lake = new Lake(this);
        icons = new Icons(this, this::open, this::showMenu);
        FrameLayout all = new FrameLayout(this);
        all.addView(lake);
        // Android's white signs stay readable on a bright wallpaper.
        shade = new View(this);
        shade.setBackground(new GradientDrawable(
                GradientDrawable.Orientation.TOP_BOTTOM, new int[] {0x80000000, 0x00000000}));
        all.addView(shade, new FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, 0));
        all.addView(icons);
        getWindow().setDecorFitsSystemWindows(false);
        // ThabiPhone's dock lies over the lower edge.
        int dock = Math.round(102 * getResources().getDisplayMetrics().density);
        all.setOnApplyWindowInsetsListener((view, insets) -> {
            int top = insets.getInsets(WindowInsets.Type.systemBars()).top;
            shade.getLayoutParams().height = 2 * top;
            shade.requestLayout();
            icons.setPadding(top / 2, top + top / 2, top / 2, dock);
            return insets;
        });
        setContentView(all);
        apps.registerCallback(changes, clock);
        kept.listen(keeping);
        wallpaper.listen(choosing);
        WallpaperManager.getInstance(this).addOnColorsChangedListener(colours, clock);
        registerReceiver(changed, new IntentFilter(Intent.ACTION_WALLPAPER_CHANGED), RECEIVER_NOT_EXPORTED);
        getSystemService(ConnectivityManager.class).registerDefaultNetworkCallback(connection, clock);
        getSystemService(AudioManager.class).registerAudioPlaybackCallback(sound, clock);
        showApps();
    }

    @Override
    protected void onDestroy() {
        getSystemService(AudioManager.class).unregisterAudioPlaybackCallback(sound);
        getSystemService(ConnectivityManager.class).unregisterNetworkCallback(connection);
        apps.unregisterCallback(changes);
        kept.leave(keeping);
        wallpaper.leave(choosing);
        WallpaperManager.getInstance(this).removeOnColorsChangedListener(colours);
        unregisterReceiver(changed);
        super.onDestroy();
    }

    @Override
    protected void onStart() {
        super.onStart();
        followTheHour();
    }

    @Override
    protected void onStop() {
        clock.removeCallbacks(hourly);
        super.onStop();
    }

    /** The home screen is where Back ends. */
    @Override
    public void onBackPressed() {}

    private void followTheHour() {
        showWallpaper();
        clock.removeCallbacks(hourly);
        LocalDateTime now = LocalDateTime.now();
        LocalDateTime next = now.truncatedTo(ChronoUnit.HOURS).plusHours(1);
        clock.postDelayed(hourly, Duration.between(now, next).toMillis() + 1000);
    }

    /** The lake hides Android's wallpaper, which then costs nothing. */
    private void showWallpaper() {
        String light = wallpaper.lake();
        if (light != null) lake.refresh(light);
        lake.setVisibility(light == null ? View.INVISIBLE : View.VISIBLE);
        int behind = WindowManager.LayoutParams.FLAG_SHOW_WALLPAPER;
        getWindow().setFlags(light == null ? behind : 0, behind);
        shade.setVisibility(light == null ? View.VISIBLE : View.INVISIBLE);
        // ThabiPhone reads Android's events anyway, and keeps a copy for its start screen.
        String now = wallpaper.name();
        if (!now.equals(shown)) EventLog.writeEvent(WALLPAPER_CHANGED, now);
        shown = now;
    }

    private void showApps() {
        List<LauncherActivityInfo> found = new ArrayList<>();
        for (String name : kept.in(Kept.DESKTOP)) found.addAll(apps.getActivityList(name, Process.myUserHandle()));
        icons.show(found);
    }

    private void open(LauncherActivityInfo app) {
        Opening.open(this, app.getComponentName(), null);
    }

    private void showMenu(View icon, LauncherActivityInfo app) {
        String name = app.getComponentName().getPackageName();
        new Menu(this)
                .item("Open", () -> open(app))
                .item("Remove from desktop", () -> kept.set(Kept.DESKTOP, name, false))
                .show(icon);
    }
}
