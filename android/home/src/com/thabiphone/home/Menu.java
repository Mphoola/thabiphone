package com.thabiphone.home;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.InsetDrawable;
import android.graphics.drawable.RippleDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.LinearLayout;
import android.widget.PopupWindow;
import android.widget.TextView;

/** A small menu that looks like the menus of ThabiPhone's dock. */
final class Menu {
    private final Context context;
    private final float density;
    private final LinearLayout list;
    private final PopupWindow window;

    Menu(Context context) {
        this.context = context;
        density = context.getResources().getDisplayMetrics().density;
        list = new LinearLayout(context);
        list.setOrientation(LinearLayout.VERTICAL);
        list.setPadding(size(6), size(6), size(6), size(6));
        GradientDrawable back = shape(0xfa143a4f, 12);
        back.setStroke(1, 0x2ef1f8fb);
        list.setBackground(back);
        list.setElevation(size(8));
        window = new PopupWindow(list, ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, true);
        window.setBackgroundDrawable(new InsetDrawable(shape(Color.TRANSPARENT, 12), 0));
        window.setElevation(size(8));
    }

    Menu item(String label, Runnable action) {
        TextView item = new TextView(context);
        item.setText(label);
        item.setTextSize(15);
        item.setTextColor(0xfff1f8fb);
        item.setGravity(Gravity.CENTER_VERTICAL);
        item.setMinHeight(size(34));
        item.setPadding(size(12), 0, size(28), 0);
        item.setBackground(new RippleDrawable(ColorStateList.valueOf(0x33f1f8fb), null, shape(Color.WHITE, 7)));
        item.setFocusable(true);
        item.setOnClickListener(view -> {
            window.dismiss();
            action.run();
        });
        list.addView(item, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        return this;
    }

    void show(View icon) {
        window.showAsDropDown(icon, icon.getWidth() / 2, -icon.getHeight() / 2);
    }

    private GradientDrawable shape(int color, int radius) {
        GradientDrawable shape = new GradientDrawable();
        shape.setColor(color);
        shape.setCornerRadius(size(radius));
        return shape;
    }

    private int size(int dp) {
        return Math.round(dp * density);
    }
}
