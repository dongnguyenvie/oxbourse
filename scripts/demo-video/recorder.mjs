/**
 * Records only the moments a step wants: `record()` runs the actions while a CDP screencast saves
 * every repaint with its time, so waits outside it never reach the video.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { sleep } from './lib.mjs';

/** A visible pointer and click ring (headless Chrome draws none); hides the dev-tools badge. */
export function pointer() {
  const install = () => {
    const style = document.createElement('style');
    style.textContent = `
      #nuxt-devtools-container, nuxt-devtools-frame { display: none !important; }
      #demo-pointer { position: fixed; z-index: 2147483647; width: 22px; height: 22px; margin: -11px 0 0 -11px;
        border-radius: 50%; background: rgba(255,255,255,.35); border: 2px solid #fff; pointer-events: none;
        box-shadow: 0 0 6px rgba(0,0,0,.6); left: -100px; top: -100px; transition: transform .12s; }
      #demo-pointer.down { transform: scale(1.8); background: rgba(240,185,11,.6); border-color: #f0b90b; }`;
    const dot = document.createElement('div');
    dot.id = 'demo-pointer';
    document.documentElement.append(style, dot);
    const move = (e) => {
      dot.style.left = `${e.clientX}px`;
      dot.style.top = `${e.clientY}px`;
    };
    addEventListener('mousemove', move, true);
    addEventListener('mousedown', () => dot.classList.add('down'), true);
    addEventListener('mouseup', () => setTimeout(() => dot.classList.remove('down'), 180), true);
  };
  try {
    localStorage.setItem('nuxt-color-mode', 'dark');
  } catch {
    // about:blank has no storage.
  }
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', install);
  else install();
}

export async function record(page, dir, id, actions) {
  const target = join(dir, id);
  mkdirSync(target, { recursive: true });
  const client = await page.context().newCDPSession(page);
  const frames = [];
  client.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
    const file = `${String(frames.length).padStart(5, '0')}.jpg`;
    writeFileSync(join(target, file), Buffer.from(data, 'base64'));
    frames.push({ file, at: metadata.timestamp });
    client.send('Page.screencastFrameAck', { sessionId }).catch(() => {});
  });
  const size = page.viewportSize();
  await client.send('Page.startScreencast', {
    format: 'jpeg',
    quality: 92,
    maxWidth: size.width * 2,
    maxHeight: size.height * 2,
  });
  const started = Date.now();
  await actions();
  const length = (Date.now() - started) / 1000;
  await client.send('Page.stopScreencast');
  await client.detach();
  if (!frames.length) throw new Error(`Scene ${id}: no frames recorded.`);
  const first = frames[0].at;
  const timed = frames.map((f, i) => ({
    file: f.file,
    seconds: Math.max(0.001, (frames[i + 1]?.at ?? first + length) - f.at),
  }));
  writeFileSync(join(target, 'frames.json'), JSON.stringify(timed));
  console.log(`  ${id}: ${length.toFixed(1)} s, ${frames.length} frames`);
}

/** Moves the pointer to the element at a speed the eye can follow, then clicks it. */
export async function click(page, locator) {
  await locator.waitFor({ timeout: 20_000 });
  await locator.scrollIntoViewIfNeeded();
  const box = await locator.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 18 });
  await sleep(180);
  await locator.click();
  await sleep(250);
}

export async function type(page, locator, text, delay = 45) {
  await click(page, locator);
  await locator.fill('');
  await locator.pressSequentially(text, { delay });
  await sleep(250);
}

export async function scroll(page, pixels, ms = 900) {
  const steps = Math.round(ms / 30);
  for (let i = 0; i < steps; i++) {
    await page.mouse.wheel(0, pixels / steps);
    await sleep(30);
  }
  await sleep(300);
}
