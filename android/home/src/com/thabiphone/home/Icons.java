package com.thabiphone.home;

import android.content.Context;
import android.content.pm.LauncherActivityInfo;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.text.TextUtils;
import android.graphics.Canvas;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;
import java.util.List;
import java.util.function.BiConsumer;
import java.util.function.Consumer;

/** The apps in columns, from the upper left corner down. */
final class Icons extends ViewGroup {
    private static final int CELL_WIDTH = 92, CELL_HEIGHT = 92, ICON = 46;

    private final float density;
    private final Consumer<LauncherActivityInfo> open;
    private final BiConsumer<View, LauncherActivityInfo> menu;

    Icons(Context context, Consumer<LauncherActivityInfo> open, BiConsumer<View, LauncherActivityInfo> menu) {
        super(context);
        this.density = getResources().getDisplayMetrics().density;
        this.open = open;
        this.menu = menu;
    }

    void show(List<LauncherActivityInfo> apps) {
        removeAllViews();
        for (LauncherActivityInfo app : apps) addView(cell(app));
    }

    private View cell(LauncherActivityInfo app) {
        TextView cell = new TextView(getContext()) {
            /** One shadow is too weak for white names on a bright wallpaper. */
            @Override
            protected void onDraw(Canvas canvas) {
                super.onDraw(canvas);
                super.onDraw(canvas);
                super.onDraw(canvas);
            }
        };
        Drawable icon = app.getBadgedIcon(0);
        icon.setBounds(0, 0, size(ICON), size(ICON));
        cell.setCompoundDrawables(null, icon, null, null);
        cell.setCompoundDrawablePadding(size(5));
        cell.setPadding(size(4), size(8), size(4), 0);
        cell.setText(app.getLabel());
        cell.setTextSize(13);
        cell.setTextColor(Color.WHITE);
        cell.setShadowLayer(size(5), 0, 0, 0xff000000);
        cell.setGravity(Gravity.CENTER_HORIZONTAL);
        cell.setMaxLines(2);
        cell.setEllipsize(TextUtils.TruncateAt.END);
        GradientDrawable shape = new GradientDrawable();
        shape.setCornerRadius(size(10));
        shape.setColor(Color.WHITE);
        cell.setBackground(new RippleDrawable(ColorStateList.valueOf(0x40ffffff), null, shape));
        cell.setFocusable(true);
        cell.setOnClickListener(view -> open.accept(app));
        cell.setOnLongClickListener(view -> {
            menu.accept(cell, app);
            return true;
        });
        // The right button of a mouse, and the menu key.
        cell.setOnContextClickListener(view -> {
            menu.accept(cell, app);
            return true;
        });
        return cell;
    }

    private int size(int dp) {
        return Math.round(dp * density);
    }

    @Override
    protected void onMeasure(int width, int height) {
        int wide = MeasureSpec.makeMeasureSpec(size(CELL_WIDTH), MeasureSpec.EXACTLY);
        int high = MeasureSpec.makeMeasureSpec(size(CELL_HEIGHT), MeasureSpec.EXACTLY);
        for (int index = 0; index < getChildCount(); index++) getChildAt(index).measure(wide, high);
        setMeasuredDimension(MeasureSpec.getSize(width), MeasureSpec.getSize(height));
    }

    @Override
    protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        int wide = size(CELL_WIDTH), high = size(CELL_HEIGHT);
        int room = bottom - top - getPaddingTop() - getPaddingBottom();
        int rows = Math.max(1, room / high);
        for (int index = 0; index < getChildCount(); index++) {
            int x = getPaddingLeft() + index / rows * wide, y = getPaddingTop() + index % rows * high;
            getChildAt(index).layout(x, y, x + wide, y + high);
        }
    }
}
