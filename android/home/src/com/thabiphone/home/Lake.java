package com.thabiphone.home;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;
import android.view.View;
import java.time.LocalTime;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The lake in the light of this hour, as in ThabiPhone's LakeScene.vue. It stands still, so
 * Android draws it once.
 */
final class Lake extends View {
    private static final float WIDTH = 1600, HEIGHT = 900;

    private enum Light {
        DAWN(0xff4a6fb0, 0xffffc9a3, 0xffa58aa8, 0xff6b6690, 0xff2c3a5e, 0xfff0a98c, 0xff2f5480, 0xffffe0a0),
        DAY(0xff2f86d8, 0xffbfe4f7, 0xff6fa3c4, 0xff3f7a9c, 0xff17485f, 0xff49b3cf, 0xff0b5f86, 0xfffff3c4),
        DUSK(0xff3b2f6e, 0xffff9a5c, 0xff9a5a78, 0xff5f3a66, 0xff261f45, 0xfff08656, 0xff33285e, 0xffffc46b),
        NIGHT(0xff050c1f, 0xff1b3a5e, 0xff1d3a55, 0xff132a42, 0xff071523, 0xff1c4a68, 0xff061322, 0xffeef3ff);

        final int high, low, far, mid, near, shallow, deep, sun;

        Light(int high, int low, int far, int mid, int near, int shallow, int deep, int sun) {
            this.high = high;
            this.low = low;
            this.far = far;
            this.mid = mid;
            this.near = near;
            this.shallow = shallow;
            this.deep = deep;
            this.sun = sun;
        }

        /** The one that the person chose, or the one of this hour. */
        static Light of(String choice) {
            for (Light light : values()) {
                if (light.name().equalsIgnoreCase(choice)) return light;
            }
            return now();
        }

        private static Light now() {
            int hour = LocalTime.now().getHour();
            if (hour >= 5 && hour < 8) return DAWN;
            if (hour >= 8 && hour < 17) return DAY;
            return hour >= 17 && hour < 19 ? DUSK : NIGHT;
        }
    }

    /** The sun on the water: left, top, right and bottom. */
    private static final float[] GLITTER = {
        1010, 588, 1170, 593, 1040, 612, 1144, 617, 985, 642, 1175, 648,
        1050, 676, 1142, 682, 1015, 716, 1165, 723,
    };

    /** Where a star is, and how large. */
    private static final float[] STARS = {
        673, 87, 1.6f, 1343, 34, 1.2f, 1107, 58, 1.6f, 1203, 39, 2.2f, 449, 29, 1.2f,
        898, 224, 1.2f, 502, 56, 2.2f, 879, 40, 2.2f, 263, 124, 2.2f, 1294, 308, 1.2f,
        822, 35, 1.2f, 105, 295, 1.2f, 603, 224, 1.2f, 1117, 70, 2.2f, 641, 296, 2.2f,
        380, 62, 2.2f, 1179, 106, 1.6f, 209, 290, 2.2f, 138, 298, 1.2f, 1277, 115, 1.6f,
        1403, 282, 1.6f, 653, 248, 2.2f, 938, 195, 1.6f, 518, 102, 2.2f, 509, 51, 2.2f,
        624, 278, 1.6f, 713, 239, 1.6f, 1257, 47, 1.2f, 347, 185, 1.2f, 90, 49, 2.2f,
        706, 189, 2.2f, 944, 45, 1.2f, 562, 252, 2.2f, 1370, 43, 1.2f, 1507, 168, 2.2f,
        592, 207, 2.2f, 720, 21, 1.6f, 737, 96, 2.2f, 249, 262, 1.2f, 456, 157, 1.2f,
        1522, 136, 1.6f, 810, 264, 1.2f, 350, 239, 1.6f, 290, 230, 2.2f, 580, 222, 1.6f,
        1408, 204, 1.2f,
    };

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private Light light;

    Lake(Context context) {
        super(context);
    }

    /** Changes the light when its hour has come, or the person chose another. */
    void refresh(String choice) {
        Light now = Light.of(choice);
        if (now == light) return;
        light = now;
        invalidate();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float scale = Math.max(getWidth() / WIDTH, getHeight() / HEIGHT);
        canvas.translate((getWidth() - WIDTH * scale) / 2, (getHeight() - HEIGHT * scale) / 2);
        canvas.scale(scale, scale);

        paint.setShader(new LinearGradient(0, 0, 0, HEIGHT * 0.68f, light.high, light.low, Shader.TileMode.CLAMP));
        canvas.drawRect(0, 0, WIDTH, HEIGHT, paint);
        paint.setShader(null);
        if (light == Light.NIGHT) {
            paint.setColor(0xb3ffffff);
            for (int star = 0; star < STARS.length; star += 3) {
                canvas.drawCircle(STARS[star], STARS[star + 1], STARS[star + 2], paint);
            }
        }
        paint.setColor(light.sun & 0x2effffff);
        canvas.drawCircle(1090, 330, 150, paint);
        paint.setColor(light.sun);
        canvas.drawCircle(1090, 330, 74, paint);

        shape(canvas, light.far, "M0 575V470c90-30 150-70 230-60 60 8 90-70 170-90 50-12 80 10 120 6 70-8 110 60 190 80 90 24 160-26 250-10 100 18 150 70 260 60 130-12 240-60 380-50V575Z");
        shape(canvas, light.mid, "M0 575v-55c120-20 220-60 330-40 120 22 190 70 320 72 80 2 130 10 170 23ZM1600 575V480c-120-10-190 34-290 48-90 12-170 20-230 47Z");
        paint.setShader(new LinearGradient(0, 570, 0, HEIGHT, light.shallow, light.deep, Shader.TileMode.CLAMP));
        canvas.drawRect(0, 570, WIDTH, HEIGHT, paint);
        paint.setShader(null);
        paint.setColor(light.sun & 0x6bffffff);
        for (int at = 0; at < GLITTER.length; at += 4) {
            canvas.drawRect(GLITTER[at], GLITTER[at + 1], GLITTER[at + 2], GLITTER[at + 3], paint);
        }
        // The boat is part of the shore: the phone's graphics lose a path as small as that.
        shape(canvas, light.near, "M0 900V800c180-50 330-10 480 40 70 24 130 44 190 60ZM1600 900V770c-150 0-280 40-420 130ZM600 714c60 18 190 18 262-4-14 32-54 44-126 44-76 0-122-10-136-40Z");
        canvas.drawCircle(730, 654, 13, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(7);
        paint.setStrokeCap(Paint.Cap.ROUND);
        canvas.drawLine(730, 714, 730, 668, paint);
        canvas.drawLine(730, 684, 788, 746, paint);
        paint.setStyle(Paint.Style.FILL);
    }

    private void shape(Canvas canvas, int color, String data) {
        Path path = path(data);
        paint.setColor(color);
        canvas.drawPath(path, paint);
    }

    private static final Pattern PART = Pattern.compile("([MmLlHhVvCcZz])([^MmLlHhVvCcZz]*)");
    private static final Pattern NUMBER = Pattern.compile("-?[0-9.]+");

    /** Reads the few commands of an SVG path that the lake is made of. */
    private static Path path(String data) {
        Path path = new Path();
        float x = 0, y = 0, startX = 0, startY = 0;
        for (Matcher part = PART.matcher(data); part.find(); ) {
            char command = part.group(1).charAt(0);
            float[] n = numbers(part.group(2));
            switch (command) {
                case 'M' -> path.moveTo(startX = x = n[0], startY = y = n[1]);
                case 'H' -> path.lineTo(x = n[0], y);
                case 'h' -> path.lineTo(x += n[0], y);
                case 'V' -> path.lineTo(x, y = n[0]);
                case 'v' -> path.lineTo(x, y += n[0]);
                case 'l' -> path.lineTo(x += n[0], y += n[1]);
                case 'c' -> {
                    for (int at = 0; at < n.length; at += 6) {
                        path.cubicTo(x + n[at], y + n[at + 1], x + n[at + 2], y + n[at + 3], x + n[at + 4], y + n[at + 5]);
                        x += n[at + 4];
                        y += n[at + 5];
                    }
                }
                case 'Z', 'z' -> {
                    path.close();
                    x = startX;
                    y = startY;
                }
                default -> throw new IllegalArgumentException(data);
            }
        }
        return path;
    }

    private static float[] numbers(String text) {
        String[] found = NUMBER.matcher(text).results().map(match -> match.group()).toArray(String[]::new);
        float[] numbers = new float[found.length];
        for (int index = 0; index < found.length; index++) numbers[index] = Float.parseFloat(found[index]);
        return numbers;
    }
}
