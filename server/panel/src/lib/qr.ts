// QR code for the authenticator app (otpauth://…), drawn in the browser: the secret never leaves the page.
import qrcode from "qrcode-generator";

/** Module matrix (true = dark). */
export function qrMatrix(text: string): boolean[][] {
  const q = qrcode(0, "M");
  q.addData(text);
  q.make();
  const n = q.getModuleCount();
  return Array.from({ length: n }, (_, r) => Array.from({ length: n }, (_, c) => q.isDark(r, c)));
}

/** SVG path of the dark modules (one unit per module). */
export function qrPath(m: boolean[][]): string {
  let d = "";
  m.forEach((row, y) => row.forEach((on, x) => on && (d += `M${x} ${y}h1v1h-1z`)));
  return d;
}
