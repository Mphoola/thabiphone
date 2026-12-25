package com.thabiphone.home;

import android.app.ActivityOptions;
import android.content.ComponentName;
import android.content.Context;
import android.content.pm.ActivityInfo;
import android.content.pm.LauncherApps;
import android.content.pm.PackageManager;
import android.graphics.Rect;
import android.os.Bundle;
import android.os.Process;
import android.view.WindowManager;

/**
 * Opens an app in a window that has its size from the first moment. Some apps, such as Facebook Lite,
 * look at their size only once, and would leave the rest of a window empty that grows afterwards.
 */
final class Opening {
    /** Android's number for a window that can be moved. */
    private static final int FREEFORM = 5;
    /** What Android's signs and ThabiPhone's dock take, in dp. */
    private static final int ABOVE = 32, DOCK = 102;

    private static int opened;

    private Opening() {}

    /** Without a place, the app gets the next free one. */
    static void open(Context context, ComponentName app, Rect place) {
        if (place == null) place = next(context, isUpright(context, app));
        Bundle options = ActivityOptions.makeBasic().setLaunchBounds(place).toBundle();
        options.putInt("android.activity.windowingMode", FREEFORM);
        context.getSystemService(LauncherApps.class).startMainActivity(app, Process.myUserHandle(), place, options);
    }

    /** Each new window lies a little beside the last one. */
    private static Rect next(Context context, boolean upright) {
        Rect screen = context.getSystemService(WindowManager.class).getMaximumWindowMetrics().getBounds();
        float density = context.getResources().getDisplayMetrics().density;
        int step = opened++ % 6 * screen.height() / 28;
        if (upright) {
            // As a phone, and as high as there is room.
            int top = Math.round(ABOVE * density), bottom = screen.height() - Math.round(DOCK * density);
            int wide = (bottom - top) * 9 / 16, left = (screen.width() - wide) / 2 + step * 2;
            return new Rect(left, top, left + wide, bottom);
        }
        int left = screen.width() * 22 / 100 + step * 2, top = screen.height() * 6 / 100 + step / 2;
        return new Rect(left, top, left + screen.width() * 40 / 100, top + screen.height() * 74 / 100);
    }

    /** Whether an app only knows the shape of a phone. */
    private static boolean isUpright(Context context, ComponentName app) {
        try {
            switch (context.getPackageManager().getActivityInfo(app, 0).screenOrientation) {
                case ActivityInfo.SCREEN_ORIENTATION_PORTRAIT:
                case ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT:
                case ActivityInfo.SCREEN_ORIENTATION_USER_PORTRAIT:
                case ActivityInfo.SCREEN_ORIENTATION_REVERSE_PORTRAIT:
                    return true;
                default:
                    return false;
            }
        } catch (PackageManager.NameNotFoundException gone) {
            return false;
        }
    }
}
