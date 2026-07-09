package com.html2pdf;

import java.util.ArrayList;
import java.util.List;

public class ConvertOptions {
    private final List<String> fontDirs;
    private String basePath;

    public ConvertOptions() {
        this.fontDirs = new ArrayList<>();
        this.basePath = null;
    }

    public ConvertOptions addFontDir(String path) {
        this.fontDirs.add(path);
        return this;
    }

    public List<String> getFontDirs() {
        return fontDirs;
    }

    public ConvertOptions setBasePath(String path) {
        this.basePath = path;
        return this;
    }

    public String getBasePath() {
        return basePath;
    }
}
