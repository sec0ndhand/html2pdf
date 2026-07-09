using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace Html2Pdf
{
    public class Html2PdfException : Exception
    {
        public Html2PdfException(string message) : base(message) { }
    }

    public class ConvertOptions
    {
        public List<string> FontDirs { get; set; } = new();
        public string? BasePath { get; set; }
    }

    public static class Html2PdfConverter
    {
        private const string LibName = "html2pdf_c_ffi";

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern IntPtr html2pdf_options_new();

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_options_add_font_dir(IntPtr opts, byte[] path);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_options_set_base_path(IntPtr opts, byte[] path);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_options_free(IntPtr opts);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern int html2pdf_convert(
            byte[] html,
            IntPtr opts,
            out IntPtr outBuf,
            out nuint outLen,
            out IntPtr outErr);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern int html2pdf_merge(
            IntPtr[] pdfs,
            nuint[] lens,
            nuint count,
            out IntPtr outBuf,
            out nuint outLen,
            out IntPtr outErr);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_buf_free(IntPtr buf, nuint len);

        [DllImport(LibName, CallingConvention = CallingConvention.Cdecl)]
        private static extern void html2pdf_err_free(IntPtr err);

        /// <summary>
        /// Converts an HTML string to PDF bytes using the native html2pdf C FFI
        /// shared library. Throws <see cref="Html2PdfException"/> on conversion
        /// failure.
        /// </summary>
        public static byte[] Convert(string html, ConvertOptions? options = null)
        {
            var opts = html2pdf_options_new();
            try
            {
                if (opts == IntPtr.Zero)
                {
                    throw new Html2PdfException("Failed to allocate conversion options");
                }

                if (options != null)
                {
                    foreach (var dir in options.FontDirs)
                    {
                        var dirBytes = Encoding.UTF8.GetBytes(dir + '\0');
                        html2pdf_options_add_font_dir(opts, dirBytes);
                    }

                    if (options.BasePath != null)
                    {
                        var basePathBytes = Encoding.UTF8.GetBytes(options.BasePath + '\0');
                        html2pdf_options_set_base_path(opts, basePathBytes);
                    }
                }

                var htmlBytes = Encoding.UTF8.GetBytes(html + '\0');
                var rc = html2pdf_convert(htmlBytes, opts, out var buf, out var len, out var err);

                if (rc != 0)
                {
                    var msg = err != IntPtr.Zero
                        ? Marshal.PtrToStringUTF8(err) ?? "Unknown error"
                        : "Conversion failed";
                    if (err != IntPtr.Zero) html2pdf_err_free(err);
                    throw new Html2PdfException(msg);
                }

                var result = new byte[(int)len];
                if (len > 0)
                {
                    Marshal.Copy(buf, result, 0, (int)len);
                }
                html2pdf_buf_free(buf, len);
                return result;
            }
            finally
            {
                html2pdf_options_free(opts);
            }
        }

        /// <summary>
        /// Merges multiple PDF documents (given as raw bytes) into a single PDF,
        /// concatenating their pages in order. Throws <see cref="Html2PdfException"/>
        /// on failure (e.g. if <paramref name="documents"/> is empty).
        /// </summary>
        public static byte[] MergePdfs(byte[][] documents)
        {
            var handles = new GCHandle[documents.Length];
            var pdfPtrs = new IntPtr[documents.Length];
            var lens = new nuint[documents.Length];

            try
            {
                for (var i = 0; i < documents.Length; i++)
                {
                    handles[i] = GCHandle.Alloc(documents[i], GCHandleType.Pinned);
                    pdfPtrs[i] = handles[i].AddrOfPinnedObject();
                    lens[i] = (nuint)documents[i].Length;
                }

                var rc = html2pdf_merge(pdfPtrs, lens, (nuint)documents.Length, out var buf, out var len, out var err);

                if (rc != 0)
                {
                    var msg = err != IntPtr.Zero
                        ? Marshal.PtrToStringUTF8(err) ?? "Unknown error"
                        : "Merge failed";
                    if (err != IntPtr.Zero) html2pdf_err_free(err);
                    throw new Html2PdfException(msg);
                }

                var result = new byte[(int)len];
                if (len > 0)
                {
                    Marshal.Copy(buf, result, 0, (int)len);
                }
                html2pdf_buf_free(buf, len);
                return result;
            }
            finally
            {
                foreach (var handle in handles)
                {
                    if (handle.IsAllocated) handle.Free();
                }
            }
        }
    }
}
