#!/usr/bin/env node
/**
 * Cuts what `tour.mjs` recorded into `docs/media/`: the MP4 (title cards, burned-in English
 * captions, EN and VI subtitle tracks), both `.vtt` files, the poster, a GIF preview and the phone
 * clip. Needs `ffmpeg` and `ffprobe` on the PATH; captions are drawn by the browser, so ffmpeg
 * needs no font support.
 */
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const MEDIA = join(ROOT, 'docs/media');
const FRAMES = join(MEDIA, '.frames');
const WORK = join(FRAMES, 'build');
const VIDEO = join(MEDIA, 'oxbourse-demo.mp4');
const steps = JSON.parse(readFileSync(join(ROOT, 'scripts/demo-video/steps.json'), 'utf8'));

const WIDTH = 1440;
const HEIGHT = 900;
const UI_HEIGHT = 810;
const BAND = HEIGHT - UI_HEIGHT;
const GOLD = '#f0b90b';
const INK = '#0b0e11';
const MAX_BYTES = 15 * 1024 * 1024;
const [MIN_SECONDS, MAX_SECONDS] = [90, 150];

function run(command, args) {
  const res = spawnSync(command, args, { encoding: 'utf8' });
  if (res.error) throw new Error(`${command} not found: install ffmpeg and put it on the PATH.`);
  if (res.status !== 0) throw new Error(`${command} failed:\n${res.stderr.slice(-2000)}`);
  return res.stdout;
}
const ffmpeg = (...args) => run('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args]);
const duration = (file) =>
  Number(run('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', file]));
const H264 = ['-c:v', 'libx264', '-crf', '28', '-preset', 'slow', '-pix_fmt', 'yuv420p', '-r', '30'];

const page = (body) => `<!doctype html><meta charset="utf-8"><style>
  * { margin: 0; box-sizing: border-box; }
  body { font-family: Inter, -apple-system, "Segoe UI", Roboto, sans-serif; color: #eaecef; overflow: hidden; }
  .fill { width: 100vw; height: 100vh; display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center; }
</style>${body}`;

const caption = (text) =>
  page(
    `<div class="fill" style="background:${INK};border-top:3px solid ${GOLD};font-size:42px;font-weight:700">${text}</div>`,
  );

const card = ({ title, subtitle }) =>
  page(`<div class="fill" style="background:radial-gradient(circle at 50% 40%, #1e2329, ${INK} 70%)">
    <div style="font-size:112px;font-weight:800;color:${GOLD};letter-spacing:-2px">${title}</div>
    <div style="width:140px;height:6px;background:${GOLD};margin:34px 0"></div>
    <div style="font-size:52px;font-weight:600">${subtitle}</div>
  </div>`);

const poster = (shot) =>
  page(`<div class="fill" style="background:url(data:image/jpeg;base64,${shot}) center/cover">
    <div class="fill" style="background:rgba(11,14,17,.78)">
      <div style="width:150px;height:150px;border-radius:50%;background:${GOLD};display:flex;align-items:center;justify-content:center">
        <div style="margin-left:14px;border-style:solid;border-width:36px 0 36px 58px;border-color:transparent transparent transparent ${INK}"></div>
      </div>
      <div style="font-size:92px;font-weight:800;color:${GOLD};margin-top:40px">Oxbourse</div>
      <div style="font-size:48px;font-weight:600;margin-top:12px">Watch the open-source exchange demo</div>
    </div>
  </div>`);

/** The recorded frames of a scene as an ffmpeg concat list. */
function frameList(id) {
  const dir = join(FRAMES, id);
  const frames = JSON.parse(readFileSync(join(dir, 'frames.json'), 'utf8'));
  const lines = frames.map((f) => `file '${join(dir, f.file)}'\nduration ${f.seconds.toFixed(4)}`);
  lines.push(`file '${join(dir, frames.at(-1).file)}'`);
  const list = join(WORK, `${id}.txt`);
  writeFileSync(list, lines.join('\n'));
  return { list, seconds: frames.reduce((sum, f) => sum + f.seconds, 0) };
}

function concat(files, out) {
  const list = join(WORK, 'segments.txt');
  writeFileSync(list, files.map((f) => `file '${f}'`).join('\n'));
  ffmpeg('-f', 'concat', '-safe', '0', '-i', list, '-c', 'copy', out);
}

const clock = (s) => new Date(Math.round(s * 1000)).toISOString().slice(11, 23);

mkdirSync(WORK, { recursive: true });
const browser = await chromium.launch();
const canvas = await browser.newPage();
async function draw(name, html, width, height) {
  const file = join(WORK, `${name}.png`);
  await canvas.setViewportSize({ width, height });
  await canvas.setContent(html);
  await canvas.screenshot({ path: file });
  return file;
}

const segments = [];
const cues = [];
let at = 0;
for (const step of steps) {
  const id = step.scene ?? `card-${step.card}`;
  const out = join(WORK, `${id}.mp4`);
  if (step.card) {
    const image = await draw(id, card(step), WIDTH, HEIGHT);
    const fadeOut = step.card === 'end' ? `,fade=t=out:st=${step.seconds - 0.5}:d=0.5` : '';
    ffmpeg(
      '-loop',
      '1',
      '-framerate',
      '30',
      '-t',
      String(step.seconds),
      '-i',
      image,
      '-vf',
      `fade=t=in:st=0:d=0.3${fadeOut},format=yuv420p`,
      ...H264,
      out,
    );
  } else {
    const image = await draw(id, caption(step.en), WIDTH, BAND);
    const { list, seconds } = frameList(step.scene);
    ffmpeg(
      '-f',
      'concat',
      '-safe',
      '0',
      '-i',
      list,
      '-i',
      image,
      '-filter_complex',
      `[0:v]fps=30,scale=${WIDTH}:${UI_HEIGHT}:flags=lanczos,pad=${WIDTH}:${HEIGHT}:0:0:color=${INK}[ui];[ui][1:v]overlay=0:${UI_HEIGHT},fade=t=in:st=0:d=0.2,format=yuv420p`,
      '-t',
      seconds.toFixed(3),
      ...H264,
      out,
    );
  }
  const length = duration(out);
  cues.push({
    from: at,
    to: at + length,
    en: step.en ?? `${step.title}: ${step.subtitle}`,
    vi: step.vi,
  });
  at += length;
  segments.push(out);
}

const vtt = (lang) =>
  `WEBVTT\n\n${cues.map((c) => `${clock(c.from)} --> ${clock(c.to - 0.05)}\n${c[lang]}\n`).join('\n')}`;
writeFileSync(join(MEDIA, 'oxbourse-demo.vtt'), vtt('en'));
writeFileSync(join(MEDIA, 'oxbourse-demo.vi.vtt'), vtt('vi'));

const silent = join(WORK, 'video.mp4');
concat(segments, silent);
// English is burned in, so neither subtitle track is on by default.
ffmpeg(
  '-i',
  silent,
  '-i',
  join(MEDIA, 'oxbourse-demo.vtt'),
  '-i',
  join(MEDIA, 'oxbourse-demo.vi.vtt'),
  '-map',
  '0:v',
  '-map',
  '1',
  '-map',
  '2',
  '-c:v',
  'copy',
  '-c:s',
  'mov_text',
  '-metadata:s:s:0',
  'language=eng',
  '-metadata:s:s:1',
  'language=vie',
  '-disposition:s:0',
  '0',
  '-disposition:s:1',
  '0',
  '-movflags',
  '+faststart',
  VIDEO,
);

const shot = readFileSync(join(MEDIA, 'screenshots/spot.jpg')).toString('base64');
const posterPng = await draw('poster', poster(shot), WIDTH, UI_HEIGHT);
ffmpeg('-i', posterPng, '-q:v', '4', join(MEDIA, 'oxbourse-demo-poster.jpg'));
await browser.close();

// GIF preview: the spot section, from its title card.
const spotAt = cues[steps.findIndex((s) => s.card === 'spot')].from;
ffmpeg(
  '-ss',
  spotAt.toFixed(2),
  '-t',
  '9',
  '-i',
  silent,
  '-vf',
  'fps=10,scale=640:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=96[p];[b][p]paletteuse=dither=bayer:bayer_scale=4',
  '-loop',
  '0',
  join(MEDIA, 'oxbourse-demo.gif'),
);

const mobile = ['mobile-home', 'mobile-spot', 'mobile-binary', 'mobile-wallet'].map((id) => {
  const { list, seconds } = frameList(id);
  const out = join(WORK, `${id}.mp4`);
  ffmpeg(
    '-f',
    'concat',
    '-safe',
    '0',
    '-i',
    list,
    '-vf',
    'fps=30,scale=390:780:flags=lanczos,format=yuv420p',
    '-t',
    seconds.toFixed(3),
    ...H264,
    out,
  );
  return out;
});
concat(mobile, join(MEDIA, 'oxbourse-demo-mobile.mp4'));

const bytes = statSync(VIDEO).size;
const seconds = duration(VIDEO);
console.log(`oxbourse-demo.mp4: ${seconds.toFixed(1)} s, ${(bytes / 1024 / 1024).toFixed(2)} MB`);
if (bytes >= MAX_BYTES) throw new Error('The video is 15 MB or more.');
if (seconds < MIN_SECONDS || seconds > MAX_SECONDS)
  throw new Error(`The video is outside ${MIN_SECONDS}-${MAX_SECONDS} s.`);
