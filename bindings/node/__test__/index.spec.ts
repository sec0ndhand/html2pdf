import { convert, convertSync, mergePdfs } from '../index.js';
import assert from 'node:assert';
import { describe, it } from 'node:test';

describe('html2pdf', () => {
  describe('convertSync', () => {
    it('converts simple HTML to PDF', () => {
      const pdf = convertSync('<html><body><p>Hello</p></body></html>');
      assert.ok(Buffer.isBuffer(pdf));
      assert.ok(pdf.length > 100);
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });

    it('converts HTML with styles', () => {
      const html = `
        <html><head><style>p { color: red; }</style></head>
        <body><p>Styled</p></body></html>
      `;
      const pdf = convertSync(html);
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });

    it('accepts font dirs option', () => {
      const pdf = convertSync('<html><body>test</body></html>', {
        fontDirs: ['/nonexistent'],
      });
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });

    it('accepts base path option', () => {
      const pdf = convertSync('<html><body>test</body></html>', {
        basePath: '.',
      });
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });
  });

  describe('convert (async)', () => {
    it('converts HTML to PDF asynchronously', async () => {
      const pdf = await convert('<html><body><p>Async</p></body></html>');
      assert.ok(Buffer.isBuffer(pdf));
      assert.strictEqual(pdf.subarray(0, 5).toString(), '%PDF-');
    });

    it('accepts options', async () => {
      const pdf = await convert('<html><body>test</body></html>', {
        fontDirs: [],
      });
      assert.ok(pdf.length > 100);
    });
  });

  describe('mergePdfs', () => {
    it('merges two PDFs into one', async () => {
      const pdfA = await convert('<html><body><p>Doc A</p></body></html>');
      const pdfB = await convert('<html><body><p>Doc B</p></body></html>');
      const merged = mergePdfs([pdfA, pdfB]);
      assert.ok(Buffer.isBuffer(merged));
      assert.strictEqual(merged.subarray(0, 5).toString(), '%PDF-');
    });

    it('throws when given no documents', () => {
      assert.throws(() => mergePdfs([]));
    });
  });
});
