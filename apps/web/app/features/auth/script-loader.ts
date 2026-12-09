const pending = new Map<string, Promise<void>>();

/** Loads a third-party script once per page; later calls share the first load. */
export function loadScript(src: string): Promise<void> {
  let load = pending.get(src);
  if (!load) {
    load = new Promise<void>((resolve, reject) => {
      const script = document.createElement('script');
      script.src = src;
      script.async = true;
      script.onload = () => resolve();
      script.onerror = () => {
        pending.delete(src);
        script.remove();
        reject(new Error(`Failed to load ${src}`));
      };
      document.head.appendChild(script);
    });
    pending.set(src, load);
  }
  return load;
}
