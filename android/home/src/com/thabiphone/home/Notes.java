package com.thabiphone.home;

import android.app.Notification;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;
import android.util.EventLog;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Hands new notifications of the chosen apps to ThabiPhone. Android runs it only while the person
 * has that switched on. What they say is only in memory here, until ThabiPhone has read it once.
 */
public final class Notes extends NotificationListenerService {
    /** Also in ThabiPhone's closing.rs. Others can read Android's log, so it gets nothing else. */
    private static final int NEW_NOTE = 7411404;
    /** What nobody has read by then is thrown away with the next one. */
    private static final long WAITING_MS = 10_000;
    private static final int MOST = 20, LONGEST = 500;
    private static final int LASTING = Notification.FLAG_ONGOING_EVENT
            | Notification.FLAG_FOREGROUND_SERVICE
            | Notification.FLAG_GROUP_SUMMARY;
    private static final String APPS = "apps";

    private static JSONArray waiting = new JSONArray();
    private static long told;

    /** The notifications that are there, so that a silent change of one stays silent. */
    private final Set<String> present = new HashSet<>();

    static synchronized JSONArray take() {
        JSONArray all = waiting;
        waiting = new JSONArray();
        return all;
    }

    private static synchronized void add(JSONObject note) {
        long now = SystemClock.elapsedRealtime();
        if (now - told > WAITING_MS) waiting = new JSONArray();
        if (waiting.length() == 0) {
            told = now;
            EventLog.writeEvent(NEW_NOTE, "new");
        }
        if (waiting.length() < MOST) waiting.put(note);
    }

    /** `apps` are package names with commas between them. */
    static void choose(Context context, String apps) {
        file(context).edit().putString(APPS, apps).commit();
    }

    private static SharedPreferences file(Context context) {
        return context.getSharedPreferences("notes", MODE_PRIVATE);
    }

    @Override
    public void onNotificationPosted(StatusBarNotification posted, RankingMap ranks) {
        Notification note = posted.getNotification();
        if (!isChosen(posted) || !isNews(note)) return;
        boolean isNew = present.add(posted.getKey());
        if (!isNew && (note.flags & Notification.FLAG_ONLY_ALERT_ONCE) != 0) return;
        int visibility = visibility(posted, ranks);
        if (visibility == Notification.VISIBILITY_SECRET) return;
        boolean open = visibility == Notification.VISIBILITY_PUBLIC;
        String name = posted.getPackageName();
        Intent opening = getPackageManager().getLaunchIntentForPackage(name);
        try {
            // Hidden contents do not even wait here.
            add(new JSONObject()
                    .put("package", name)
                    .put("activity", opening == null ? null : opening.getComponent().getClassName())
                    .put("app", label(name))
                    .put("number", posted.getKey().hashCode())
                    .put("audience", open ? "public" : "private")
                    .put("title", open ? text(note, Notification.EXTRA_TITLE) : "")
                    .put("text", open ? text(note, Notification.EXTRA_TEXT) : ""));
        } catch (JSONException impossible) {
            throw new IllegalStateException(impossible);
        }
    }

    @Override
    public void onNotificationRemoved(StatusBarNotification gone) {
        present.remove(gone.getKey());
    }

    @Override
    public void onListenerDisconnected() {
        present.clear();
        take();
    }

    private boolean isChosen(StatusBarNotification posted) {
        String apps = file(this).getString(APPS, "");
        return posted.getUser().equals(Process.myUserHandle())
                && Arrays.asList(apps.split(",")).contains(posted.getPackageName());
    }

    /** Not what goes on, plays, counts, or only stands for others. */
    private static boolean isNews(Notification note) {
        Bundle extras = note.extras;
        String style = extras.getString(Notification.EXTRA_TEMPLATE, "");
        return (note.flags & LASTING) == 0
                && !Notification.CATEGORY_TRANSPORT.equals(note.category)
                && !Notification.CATEGORY_PROGRESS.equals(note.category)
                && !extras.containsKey(Notification.EXTRA_MEDIA_SESSION)
                && !style.endsWith("MediaStyle")
                && extras.getInt(Notification.EXTRA_PROGRESS_MAX) == 0
                && !extras.getBoolean(Notification.EXTRA_PROGRESS_INDETERMINATE);
    }

    /** The stricter one of what the app and the person want. */
    private static int visibility(StatusBarNotification posted, RankingMap ranks) {
        int visibility = posted.getNotification().visibility;
        Ranking rank = new Ranking();
        if (!ranks.getRanking(posted.getKey(), rank)) return visibility;
        int wish = rank.getLockscreenVisibilityOverride();
        return wish == Ranking.VISIBILITY_NO_OVERRIDE ? visibility : Math.min(visibility, wish);
    }

    private static String text(Notification note, String part) {
        CharSequence text = note.extras.getCharSequence(part);
        if (text == null) return "";
        return text.length() > LONGEST ? text.subSequence(0, LONGEST) + "\u2026" : text.toString();
    }

    private String label(String name) {
        PackageManager packages = getPackageManager();
        try {
            return packages.getApplicationLabel(packages.getApplicationInfo(name, 0)).toString();
        } catch (PackageManager.NameNotFoundException gone) {
            return name;
        }
    }
}
