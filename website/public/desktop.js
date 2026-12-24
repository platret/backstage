export const SPEECH =
  'Nora once drove four hours to bring me a spare key. She stayed for soup, fixed the kitchen light and was home again before midnight. That is who you are marrying, Elias. Keep a spare key with her. You will need it more often than you think.';

const WIDE = { width: 1280, height: 800, paper: [96, 92, 620, 640], chat: [760, 150, 424, 520] };
const NARROW = { width: 640, height: 480, paper: [24, 58, 420, 396], chat: [196, 84, 420, 372] };

const INK = '#1d2126';
const QUIET = '#6b737c';

export const layout = (narrow) => (narrow ? NARROW : WIDE);

function wrap(pen, text, width) {
  const lines = [''];
  for (const word of text.split(' ')) {
    const longer = lines.at(-1) ? `${lines.at(-1)} ${word}` : word;
    if (pen.measureText(longer).width > width) lines.push(word);
    else lines[lines.length - 1] = longer;
  }
  return lines;
}

function box(pen, [x, y, width, height], radius, fill) {
  pen.beginPath();
  pen.roundRect(x, y, width, height, radius);
  pen.fillStyle = fill;
  pen.fill();
}

function say(pen, text, x, y, { size = 15, weight = 450, fill = INK, align = 'left' } = {}) {
  pen.font = `${weight} ${size}px Figtree, sans-serif`;
  pen.textAlign = align;
  pen.fillStyle = fill;
  pen.fillText(text, x, y);
}

function pane(pen, place, title, fill) {
  const [x, y, width] = place;
  pen.save();
  pen.shadowColor = 'rgb(20 45 70 / 0.34)';
  pen.shadowBlur = 60;
  pen.shadowOffsetY = 26;
  box(pen, place, 14, fill);
  pen.restore();
  ['#f2655c', '#f3bd4e', '#5fc454'].forEach((colour, i) =>
    box(pen, [x + 18 + i * 20, y + 17, 12, 12], 6, colour),
  );
  say(pen, title, x + width / 2, y + 28, { size: 14, weight: 650, fill: QUIET, align: 'center' });
}

function wallpaper(pen, { width, height }) {
  const sky = pen.createLinearGradient(0, 0, 0, height);
  sky.addColorStop(0, '#9cc4dc');
  sky.addColorStop(0.6, '#dbe8ea');
  sky.addColorStop(1, '#f3e6d4');
  pen.fillStyle = sky;
  pen.fillRect(0, 0, width, height);
  [
    ['#7fa9bf', 0.6, 0.09, 0.8],
    ['#54869f', 0.71, 0.07, 2.6],
    ['#2f617b', 0.83, 0.06, 4.4],
  ].forEach(([colour, level, swell, shift]) => {
    pen.beginPath();
    pen.moveTo(0, height);
    for (let x = 0; x <= width; x += 8) {
      const share = (x / width) * 5 + shift;
      pen.lineTo(x, height * (level + swell * Math.sin(share) * Math.cos(share * 0.37)));
    }
    pen.lineTo(width, height);
    pen.fillStyle = colour;
    pen.fill();
  });
}

function menu(pen, width) {
  pen.fillStyle = 'rgb(255 255 255 / 0.6)';
  pen.fillRect(0, 0, width, 32);
  say(pen, 'Writer', 22, 21, { weight: 750 });
  ['File', 'Edit', 'Format'].forEach((word, i) => say(pen, word, 88 + i * 50, 21));
  say(pen, 'You', width - 22, 21, { weight: 700, align: 'right' });
}

function paper(pen, place, typed, caret) {
  const [x, y, width, height] = place;
  pane(pen, place, 'Wedding speech', '#ffffff');
  const inset = width / 10;
  say(pen, 'For Nora and Elias', x + inset, y + 116, { size: 34, weight: 750 });
  pen.save();
  pen.beginPath();
  pen.rect(x, y, width, height);
  pen.clip();
  pen.font = '450 21px Figtree, sans-serif';
  const lines = wrap(pen, SPEECH.slice(0, typed), width - inset * 2);
  lines.forEach((line, i) => say(pen, line, x + inset, y + 168 + i * 36, { size: 21 }));
  if (caret) {
    const end = x + inset + pen.measureText(lines.at(-1)).width + 2;
    box(pen, [end, y + 149 + (lines.length - 1) * 36, 2.5, 25], 1, '#1769c9');
  }
  pen.restore();
}

function thumbnail(pen, x, y) {
  const back = pen.createLinearGradient(x, y, x, y + 92);
  back.addColorStop(0, '#8f2034');
  back.addColorStop(1, '#4a101b');
  box(pen, [x, y, 148, 92], 10, back);
  box(pen, [x + 22, y + 15, 104, 64], 6, '#ffffff');
  box(pen, [x + 32, y + 26, 52, 7], 3, INK);
  box(pen, [x + 32, y + 40, 84, 6], 3, '#dfe3e6');
  box(pen, [x + 32, y + 58, 84, 12], 4, '#1f7a52');
}

function bubble(pen, [x, y, width], lines, { mine = false, picture = false } = {}) {
  pen.font = '450 17px Figtree, sans-serif';
  const broad = Math.max(...lines.map((line) => pen.measureText(line).width)) + 32;
  const tall = lines.length * 24 + 20 + (picture ? 106 : 0);
  const left = mine ? x + width - 20 - broad : x + 20;
  box(pen, [left, y, broad, tall], 18, mine ? '#1769c9' : '#e9edf0');
  lines.forEach((line, i) =>
    say(pen, line, left + 16, y + 28 + i * 24, { size: 17, fill: mine ? '#ffffff' : INK }),
  );
  if (picture) thumbnail(pen, left + 16, y + tall - 106);
  return y + tall + 12;
}

const ASK = ['Can you check that booking', 'works in my new app?'];
const ANSWER = ['Booking works. One bug: the price', 'stays at €36 for four guests.'];

function chat(pen, place, { replies, time, ask = ASK, answer = ANSWER }) {
  const [x, y, width, height] = place;
  const picture = height > 500;
  pane(pen, place, 'Your agent', '#fbfcfc');
  let next = y + 62;
  const add = (lines, how) => {
    next = bubble(pen, [x, next, width], lines, how);
  };
  add(ask, { mine: true });
  if (replies > 0) add(['On it. I’ll do that backstage.']);
  if (replies > 1) {
    add(answer, { picture });
  } else if (replies > 0) {
    [0, 1, 2].forEach((i) => {
      const lift = Math.max(0, Math.sin(time * 5 - i * 0.8)) * 5;
      box(pen, [x + 30 + i * 14, next + 10 - lift, 8, 8], 4, '#9aa5ad');
    });
  }
  box(pen, [x + 18, y + height - 58, width - 36, 40], 20, '#eef1f3');
  say(pen, 'Message', x + 36, y + height - 33, { size: 16, fill: QUIET });
}

export function paint(canvas, narrow, { typed, caret, ...talk }, scene = layout(narrow)) {
  const pen = canvas.getContext('2d');
  pen.setTransform(canvas.width / scene.width, 0, 0, canvas.height / scene.height, 0, 0);
  wallpaper(pen, scene);
  paper(pen, scene.paper, typed, caret);
  chat(pen, scene.chat, talk);
  menu(pen, scene.width);
}
