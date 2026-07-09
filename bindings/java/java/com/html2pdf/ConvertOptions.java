package com.html2pdf;

import java.util.ArrayList;
import java.util.List;

public class ConvertOptions {
    private final List<String> fontDirs;

    public ConvertOptions() {
        this.fontDirs = new ArrayList<>();
    }

    public ConvertOptions addFontDir(String path) {
        this.fontDirs.add(path);
        return this;
    }

    public List<String> getFontDirs() {
        return fontDirs;
    }
}
