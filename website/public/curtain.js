const CORNERS = `attribute vec2 at; void main() { gl_Position = vec4(at, 0.0, 1.0); }`;

const CLOTH = `
precision highp float;
uniform sampler2D cloth;
uniform vec2 size;
uniform vec3 drawn;
uniform float top, hem, time, pleats, slack;

void main() {
  vec2 at = gl_FragCoord.xy / size;
  float y = 1.0 - at.y;
  float x = min(at.x, 1.0 - at.x) * 2.0;
  float side = at.x < 0.5 ? 0.0 : 1.0;

  float above = clamp(1.0 - y / 0.6, 0.0, 1.0);
  float below = smoothstep(0.6, 1.0, y);
  float rest = mix(mix(drawn.y, drawn.x, pow(above, 0.62)), drawn.z, below);
  float open = max(0.0, mix(top, hem, y * y) - 0.004);
  float folded = clamp(slack + open * 1.6, 0.0, 1.0);
  float sway = sin(time * 0.7 + y * 4.0 + side * 2.0) * 0.006 * y * folded;
  float edge = max(0.02, mix(1.0, rest, open) + sway);

  float along = x / edge;
  float uneven = along + 0.035 * sin(along * 9.0 + side * 1.3) + 0.018 * sin(along * 23.0 + 2.0 + side);
  float turn = uneven * pleats * 6.2832 + sin(y * 2.6 + along * 7.0 + time * 0.45 + side) * 0.7 * folded;
  float wave = sin(turn);
  float small = sin(turn * 2.3 + 1.7);
  float pulled = along + folded * 0.75 * cos(turn) / (pleats * 6.2832);
  vec3 colour = texture2D(cloth, vec2(side < 0.5 ? pulled * 0.5 : 1.0 - pulled * 0.5, y)).rgb;

  float ridge = pow(0.5 + 0.5 * wave, 1.4);
  float deep = mix(0.5, 1.0, slack);
  float light = 1.04 - deep * (0.68 - 0.64 * ridge - 0.06 * small);
  light += 0.1 * pow(ridge, 7.0);
  light *= 1.0 - 0.3 * exp(-pow((y - 0.6) * 11.0, 2.0)) * max(0.0, drawn.x - drawn.y) * 2.0 * open;
  colour *= mix(1.0, light, folded);

  float soft = 1.5 / size.x;
  float cover = 1.0 - smoothstep(1.0 - soft * 2.0, 1.0 + soft * 2.0, along);
  if (open < 0.0005 && slack == 0.0) cover = 1.0;
  float shade = 0.5 * exp(-(x - edge) * 22.0) * smoothstep(0.0, 0.06, open);
  gl_FragColor = vec4(colour * cover, cover + (1.0 - cover) * shade);
}`;

function program(gl) {
  const made = gl.createProgram();
  for (const [kind, source] of [
    [gl.VERTEX_SHADER, CORNERS],
    [gl.FRAGMENT_SHADER, CLOTH],
  ]) {
    const shader = gl.createShader(kind);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(made, shader);
  }
  gl.linkProgram(made);
  gl.useProgram(made);
  return made;
}

export function spring(value, { stiffness, damping }) {
  return {
    value,
    speed: 0,
    goal: value,
    step(seconds) {
      for (let left = seconds; left > 0; left -= 1 / 240) {
        const slice = Math.min(left, 1 / 240);
        this.speed += ((this.goal - this.value) * stiffness - this.speed * damping) * slice;
        this.value += this.speed * slice;
      }
      return this.value;
    },
    jump(to) {
      this.value = this.goal = to;
      this.speed = 0;
    },
  };
}

export function hang(canvas, { picture, drawn, pleats, slack, sharpness, open, feel }) {
  const gl = canvas.getContext('webgl', { antialias: false });
  if (!gl) return null;

  const made = program(gl);
  const put = (name) => gl.getUniformLocation(made, name);
  const places = Object.fromEntries(
    ['size', 'drawn', 'top', 'hem', 'time', 'pleats', 'slack'].map((name) => [name, put(name)]),
  );
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(made, 'at');
  gl.enableVertexAttribArray(at);
  gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);

  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  for (const [what, how] of [
    [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
    [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
    [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
    [gl.TEXTURE_MAG_FILTER, gl.LINEAR],
  ]) {
    gl.texParameteri(gl.TEXTURE_2D, what, how);
  }

  const top = spring(open, feel);
  const hem = spring(open, { stiffness: feel.stiffness * 0.55, damping: feel.damping * 0.5 });

  return {
    top,
    hem,
    print() {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, picture);
    },
    fit() {
      const scale = Math.min(devicePixelRatio, sharpness);
      canvas.width = Math.round(canvas.clientWidth * scale);
      canvas.height = Math.round(canvas.clientHeight * scale);
      gl.viewport(0, 0, canvas.width, canvas.height);
    },
    draw(seconds, time) {
      top.step(seconds);
      hem.goal = top.value;
      hem.step(seconds);
      gl.uniform2f(places.size, canvas.width, canvas.height);
      gl.uniform3f(places.drawn, ...drawn());
      gl.uniform1f(places.top, top.value);
      gl.uniform1f(places.hem, hem.value);
      gl.uniform1f(places.time, time);
      gl.uniform1f(places.pleats, pleats());
      gl.uniform1f(places.slack, slack);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    set(to) {
      top.jump(to);
      hem.jump(to);
    },
  };
}

export function velvet() {
  const picture = document.createElement('canvas');
  [picture.width, picture.height] = [2, 256];
  const pen = picture.getContext('2d');
  const red = pen.createLinearGradient(0, 0, 0, 256);
  red.addColorStop(0, '#d43a46');
  red.addColorStop(0.55, '#b21c31');
  red.addColorStop(1, '#860f22');
  pen.fillStyle = red;
  pen.fillRect(0, 0, 2, 256);
  return picture;
}
