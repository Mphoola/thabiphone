package com.thabiphone.home;

import android.inputmethodservice.InputMethodService;
import android.view.KeyEvent;
import android.view.inputmethod.EditorInfo;

/**
 * The keyboard of somebody who types on the computer: it shows nothing at all. Every key goes to the
 * app as it comes. Google's keyboard keeps a black strip at the lower edge in this case.
 */
public final class Keys extends InputMethodService {
    @Override
    public boolean onEvaluateInputViewShown() {
        super.onEvaluateInputViewShown();
        return false;
    }

    @Override
    public boolean onEvaluateFullscreenMode() {
        return false;
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (!isSpaceOfPassword(code)) {
            return super.onKeyDown(code, event);
        }
        getCurrentInputConnection().commitText(" ", 1);
        return true;
    }

    @Override
    public boolean onKeyUp(int code, KeyEvent event) {
        return isSpaceOfPassword(code) || super.onKeyUp(code, event);
    }

    /** Android's lock screen takes the space key for "go back", also in the middle of a password. */
    private boolean isSpaceOfPassword(int code) {
        EditorInfo field = getCurrentInputEditorInfo();
        return code == KeyEvent.KEYCODE_SPACE
                && field != null
                && "com.android.systemui".equals(field.packageName)
                && getCurrentInputConnection() != null;
    }
}
