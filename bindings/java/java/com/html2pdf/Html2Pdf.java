package com.html2pdf;

public class Html2Pdf {
    private static boolean loaded = false;

    private static synchronized void ensureLoaded() {
        if (!loaded) {
            System.loadLibrary("html2pdf_java");
            loaded = true;
        }
    }

    public static byte[] convert(String html) throws Html2PdfException {
        return convert(html, new ConvertOptions());
    }

    public static byte[] convert(String html, ConvertOptions options) throws Html2PdfException {
        ensureLoaded();
        return nativeConvert(html, options.getFontDirs().toArray(new String[0]), options.getBasePath());
    }

    public static byte[] mergePdfs(byte[][] documents) throws Html2PdfException {
        ensureLoaded();
        return nativeMergePdfs(documents);
    }

    private static native byte[] nativeConvert(String html, String[] fontDirs, String basePath) throws Html2PdfException;

    private static native byte[] nativeMergePdfs(byte[][] documents) throws Html2PdfException;
}
