// 「[Opus 5.6] sacred-error is one package for a page and a Worker, and is type-checked whole. What of a」
// 「[Opus 5.6] page it names, @cloudflare/workers-types does not know: said here, and used by nothing here.」
interface Storage {
  readonly length: number;
  key(index: number): string | null;
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}
declare function clearTimeout(id: number | undefined): void;
