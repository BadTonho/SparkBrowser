// Spark's Wallpaper Engine scene player: the WebGL 2 side (programs, textures, render targets, drawing).
//
// Everything is drawn the way Direct3D sees it: in every texture and render target the first row is
// the top of the picture (the translated vertex shaders turn their output upside down for this), and
// only the last step, drawing the scene on the canvas, turns it back.
(() => {
  const scene = (globalThis.SparkScene ??= {});

  // Draws a texture where a matrix puts it, with a color and opacity: the last step of every layer.
  const COMPOSITE_VS = `#version 300 es
in vec3 a_Position;
in vec2 a_TexCoord;
uniform mat4 u_Matrix;
out vec2 v_TexCoord;
void main() {
  gl_Position = u_Matrix * vec4(a_Position, 1.0);
  gl_Position.y = -gl_Position.y;
  v_TexCoord = a_TexCoord;
}`;
  const COMPOSITE_FS = `#version 300 es
precision highp float;
in vec2 v_TexCoord;
uniform sampler2D u_Texture;
uniform vec4 u_Color;
uniform float u_Brightness;
out vec4 color;
void main() {
  color = texture(u_Texture, v_TexCoord);
  color.rgb *= u_Color.rgb * u_Brightness;
  color.a *= u_Color.a;
}`;
  // The scene on the canvas: the right part of it (covering the window) and the right way up.
  const SCREEN_VS = `#version 300 es
in vec2 a_Position;
uniform vec4 u_Crop;
out vec2 v_TexCoord;
void main() {
  gl_Position = vec4(a_Position, 0.0, 1.0);
  vec2 t = vec2(a_Position.x, -a_Position.y) * 0.5 + 0.5;
  v_TexCoord = u_Crop.xy + t * u_Crop.zw;
}`;
  const SCREEN_FS = `#version 300 es
precision highp float;
in vec2 v_TexCoord;
uniform sampler2D u_Texture;
out vec4 color;
void main() { color = vec4(texture(u_Texture, v_TexCoord).rgb, 1.0); }`;

  // Particles: one quad per particle, from rows of numbers (see particles.js). A trail stretches the
  // quad along the particle's path; otherwise it is turned by its rotation. As Wallpaper Engine's
  // genericparticle shader does, the color is the texture times the particle's color, times overbright.
  const PARTICLE_VS = `#version 300 es
in vec2 a_Corner;
in vec4 a_PositionSize;
in vec4 a_RotationColor;
in vec4 a_AlphaFrame;
in vec4 a_FrameTrail;
uniform mat4 u_Matrix;
uniform float u_Ratio;
uniform vec3 u_Right;
uniform vec3 u_Up;
out vec2 v_TexCoord;
out vec4 v_Color;
void main() {
  vec3 position = a_PositionSize.xyz;
  float size = a_PositionSize.w;
  vec2 trail = a_FrameTrail.yz;
  vec2 offset;
  if (dot(trail, trail) > 0.0) {
    vec2 along = normalize(trail);
    vec2 across = vec2(along.y, -along.x);
    offset = across * a_Corner.x * size + trail * a_Corner.y * size * u_Ratio;
  } else {
    float c = cos(a_RotationColor.x), s = sin(a_RotationColor.x);
    vec2 local = vec2(a_Corner.x * size, a_Corner.y * size * u_Ratio);
    offset = vec2(local.x * c - local.y * s, local.x * s + local.y * c);
  }
  gl_Position = u_Matrix * vec4(position + u_Right * offset.x + u_Up * offset.y, 1.0);
  gl_Position.y = -gl_Position.y;
  vec2 t = vec2(a_Corner.x + 0.5, 0.5 - a_Corner.y);
  v_TexCoord = vec2(mix(a_AlphaFrame.y, a_AlphaFrame.w, t.x), mix(a_AlphaFrame.z, a_FrameTrail.x, t.y));
  v_Color = vec4(a_RotationColor.yzw, a_AlphaFrame.x);
}`;
  const PARTICLE_FS = `#version 300 es
precision highp float;
in vec2 v_TexCoord;
in vec4 v_Color;
uniform sampler2D u_Texture;
uniform float u_Overbright;
uniform int u_Format;
out vec4 color;
void main() {
  vec4 sampled = texture(u_Texture, v_TexCoord);
  // One- and two-channel textures, read as Wallpaper Engine reads them (ConvertTexture0Format).
  if (u_Format == 9 || u_Format == 11) sampled = vec4(1.0, 1.0, 1.0, sampled.r);
  else if (u_Format == 8 || u_Format == 10) sampled = sampled.rrrg;
  color = v_Color * sampled;
  color.rgb *= u_Overbright;
}`;

  // Bloom, as Wallpaper Engine draws it without HDR: the bright parts of the scene, a quarter of its
  // size (downsample_quarter_bloom), blurred across and down (blur_h_bloom, blur_v), added back on top.
  const PASS_VS = `#version 300 es
in vec3 a_Position;
in vec2 a_TexCoord;
out vec2 v_TexCoord;
void main() {
  gl_Position = vec4(a_Position, 1.0);
  v_TexCoord = a_TexCoord;
}`;
  const BRIGHT_FS = `#version 300 es
precision highp float;
in vec2 v_TexCoord;
uniform sampler2D u_Texture;
uniform vec2 u_Texel;
uniform float u_Strength;
uniform float u_Threshold;
uniform vec3 u_Tint;
out vec4 color;
void main() {
  vec3 albedo = (texture(u_Texture, v_TexCoord - u_Texel).rgb + texture(u_Texture, v_TexCoord + u_Texel).rgb +
    texture(u_Texture, v_TexCoord + vec2(-u_Texel.x, u_Texel.y)).rgb + texture(u_Texture, v_TexCoord + vec2(u_Texel.x, -u_Texel.y)).rgb) * 0.25;
  float scale = max(max(albedo.x, albedo.y), albedo.z);
  albedo *= clamp(scale - u_Threshold, 0.0, 1.0);
  float grey = dot(vec3(0.2989, 0.5870, 0.1140), albedo);
  albedo = albedo * 2.0 - grey;
  color = vec4(max(vec3(0.0), albedo * u_Strength * u_Tint), 1.0);
}`;
  // Bloom with HDR: what is brighter than the threshold (softened by the feather), halved in size over
  // and over (bloomhdriterations), each size blurred, then added back up from the smallest, the larger
  // the scatter the more the wide glow counts.
  const HDR_BRIGHT_FS = `#version 300 es
precision highp float;
in vec2 v_TexCoord;
uniform sampler2D u_Texture;
uniform vec2 u_Texel;
uniform float u_Threshold;
uniform float u_Feather;
out vec4 color;
void main() {
  vec3 albedo = (texture(u_Texture, v_TexCoord - u_Texel).rgb + texture(u_Texture, v_TexCoord + u_Texel).rgb +
    texture(u_Texture, v_TexCoord + vec2(-u_Texel.x, u_Texel.y)).rgb + texture(u_Texture, v_TexCoord + vec2(u_Texel.x, -u_Texel.y)).rgb) * 0.25;
  albedo = min(albedo, vec3(64.0));
  float brightness = max(max(albedo.x, albedo.y), albedo.z);
  float knee = max(u_Threshold * u_Feather, 0.00001);
  float soft = clamp(brightness - u_Threshold + knee, 0.0, 2.0 * knee);
  soft = soft * soft / (4.0 * knee);
  float kept = max(soft, brightness - u_Threshold) / max(brightness, 0.00001);
  color = vec4(albedo * kept, 1.0);
}`;
  const BLUR_FS = `#version 300 es
precision highp float;
in vec2 v_TexCoord;
uniform sampler2D u_Texture;
uniform vec2 u_Step;
out vec4 color;
const float WEIGHTS[7] = float[7](0.171834, 0.156756, 0.119007, 0.075189, 0.039533, 0.017298, 0.006299);
void main() {
  vec3 sum = texture(u_Texture, v_TexCoord).rgb * WEIGHTS[0];
  for (int i = 1; i < 7; i++) {
    sum += texture(u_Texture, v_TexCoord + u_Step * float(i)).rgb * WEIGHTS[i];
    sum += texture(u_Texture, v_TexCoord - u_Step * float(i)).rgb * WEIGHTS[i];
  }
  color = vec4(sum, 1.0);
}`;

  function createRenderer(canvas) {
    const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, stencil: false, premultipliedAlpha: false, powerPreference: 'high-performance' });
    if (!gl) throw new Error('this computer cannot use WebGL 2');
    const maxSize = Math.min(gl.getParameter(gl.MAX_TEXTURE_SIZE), 8192);
    const quad = gl.createBuffer();
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, quad);

    function shader(type, source) {
      const object = gl.createShader(type);
      gl.shaderSource(object, source);
      gl.compileShader(object);
      if (!gl.getShaderParameter(object, gl.COMPILE_STATUS)) {
        const log = gl.getShaderInfoLog(object) || 'unknown error';
        gl.deleteShader(object);
        throw new Error(log.trim().slice(0, 600));
      }
      return object;
    }

    // A linked program with what it reads: its uniforms (name -> { location, type, size }) and attributes.
    function program(vertex, fragment) {
      const vs = shader(gl.VERTEX_SHADER, vertex);
      let fs;
      try { fs = shader(gl.FRAGMENT_SHADER, fragment); } catch (error) { gl.deleteShader(vs); throw error; }
      const object = gl.createProgram();
      gl.attachShader(object, vs);
      gl.attachShader(object, fs);
      gl.linkProgram(object);
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      if (!gl.getProgramParameter(object, gl.LINK_STATUS)) {
        const log = gl.getProgramInfoLog(object) || 'unknown error';
        gl.deleteProgram(object);
        throw new Error(log.trim().slice(0, 600));
      }
      const uniforms = {};
      const count = gl.getProgramParameter(object, gl.ACTIVE_UNIFORMS);
      for (let i = 0; i < count; i++) {
        const info = gl.getActiveUniform(object, i);
        const name = info.name.replace(/\[0\]$/, '');
        uniforms[name] = { location: gl.getUniformLocation(object, info.name), type: info.type, size: info.size };
      }
      return {
        object,
        uniforms,
        position: gl.getAttribLocation(object, 'a_Position'),
        texCoord: gl.getAttribLocation(object, 'a_TexCoord'),
        attributes: new Map(),
      };
    }

    const SAMPLERS = new Set([gl.SAMPLER_2D, gl.INT_SAMPLER_2D, gl.UNSIGNED_INT_SAMPLER_2D]);
    // Sets a uniform from a list of numbers, whatever its type; shorter lists are padded with zeros.
    function setUniform(info, values) {
      const { location, type, size } = info;
      const need = { [gl.FLOAT]: 1, [gl.FLOAT_VEC2]: 2, [gl.FLOAT_VEC3]: 3, [gl.FLOAT_VEC4]: 4, [gl.INT]: 1, [gl.BOOL]: 1,
        [gl.INT_VEC2]: 2, [gl.INT_VEC3]: 3, [gl.INT_VEC4]: 4, [gl.FLOAT_MAT3]: 9, [gl.FLOAT_MAT4]: 16, [gl.FLOAT_MAT2]: 4 }[type];
      if (!need || SAMPLERS.has(type)) return;
      const data = new Float32Array(need * size);
      for (let i = 0; i < data.length && i < values.length; i++) data[i] = Number(values[i]) || 0;
      switch (type) {
        case gl.FLOAT: gl.uniform1fv(location, data); break;
        case gl.FLOAT_VEC2: gl.uniform2fv(location, data); break;
        case gl.FLOAT_VEC3: gl.uniform3fv(location, data); break;
        case gl.FLOAT_VEC4: gl.uniform4fv(location, data); break;
        case gl.FLOAT_MAT2: gl.uniformMatrix2fv(location, false, data); break;
        case gl.FLOAT_MAT3: gl.uniformMatrix3fv(location, false, data); break;
        case gl.FLOAT_MAT4: gl.uniformMatrix4fv(location, false, data); break;
        case gl.INT: case gl.BOOL: gl.uniform1iv(location, Int32Array.from(data, Math.round)); break;
        case gl.INT_VEC2: gl.uniform2iv(location, Int32Array.from(data, Math.round)); break;
        case gl.INT_VEC3: gl.uniform3iv(location, Int32Array.from(data, Math.round)); break;
        case gl.INT_VEC4: gl.uniform4iv(location, Int32Array.from(data, Math.round)); break;
      }
    }

    // flags (Wallpaper Engine): 1 = no smoothing, 2 = clamp at the edges (otherwise the picture repeats).
    function textureParameters(flags, mipmaps) {
      const nearest = flags & 1;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, nearest ? gl.NEAREST : gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, nearest ? gl.NEAREST : mipmaps ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
      const wrap = flags & 2 ? gl.CLAMP_TO_EDGE : gl.REPEAT;
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrap);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrap);
    }

    // A texture of `width` x `height` holding `source` (RGBA bytes, a picture or a video frame) at its top left.
    function texture(width, height, source, flags = 0, mipmapsWanted = true) {
      const object = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, object);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      if (source instanceof Uint8Array) {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, source);
      } else {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
        if (source) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, source);
      }
      const mipmaps = mipmapsWanted && Boolean(source) && !(flags & 1);
      if (mipmaps) gl.generateMipmap(gl.TEXTURE_2D);
      textureParameters(flags, mipmaps);
      return { object, width, height, flags, mipmaps };
    }
    function update(target, source) {
      gl.bindTexture(gl.TEXTURE_2D, target.object);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, source);
      if (target.mipmaps) gl.generateMipmap(gl.TEXTURE_2D);
    }

    // Colours above white can be kept only where the web engine can draw into half floats.
    const floatColors = Boolean(gl.getExtension('EXT_color_buffer_float'));

    // A render target: a texture to draw into, with a depth buffer when 3D models are drawn into it.
    // With `mipmaps`, smaller copies of it are made on demand (`mipmap`), for blurred reads. With `hdr`
    // it keeps colours brighter than white (half floats), when the web engine can; `item.hdr` says so.
    function target(width, height, { depth = false, mipmaps = false, hdr = false } = {}) {
      width = Math.max(1, Math.min(maxSize, Math.round(width)));
      height = Math.max(1, Math.min(maxSize, Math.round(height)));
      const made = texture(width, height, null, 2);
      const framebuffer = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
      made.hdr = false;
      if (hdr && floatColors) {
        gl.bindTexture(gl.TEXTURE_2D, made.object);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, made.width, made.height, 0, gl.RGBA, gl.HALF_FLOAT, null);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, made.object, 0);
        made.hdr = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
        if (!made.hdr) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, made.width, made.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      }
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, made.object, 0);
      let depthbuffer = null;
      if (depth) {
        depthbuffer = gl.createRenderbuffer();
        gl.bindRenderbuffer(gl.RENDERBUFFER, depthbuffer);
        gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT24, made.width, made.height);
        gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depthbuffer);
      }
      clear(made.width, made.height, [0, 0, 0, 0]);
      const item = { ...made, framebuffer, depthbuffer };
      if (mipmaps) {
        item.levels = Math.floor(Math.log2(Math.max(made.width, made.height)));
        mipmap(item);
      }
      return item;
    }
    // Makes the smaller copies of a target after drawing into it.
    function mipmap(item) {
      gl.bindTexture(gl.TEXTURE_2D, item.object);
      gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    }
    function release(item) {
      if (!item) return;
      if (item.depthbuffer) gl.deleteRenderbuffer(item.depthbuffer);
      if (item.framebuffer) gl.deleteFramebuffer(item.framebuffer);
      if (item.object) gl.deleteTexture(item.object);
    }
    function bindTarget(item) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, item?.framebuffer ?? null);
      gl.viewport(0, 0, item ? item.width : canvas.width, item ? item.height : canvas.height);
    }
    function clear(width, height, rgba, depth = false) {
      gl.viewport(0, 0, width, height);
      gl.clearColor(rgba[0], rgba[1], rgba[2], rgba[3]);
      if (depth) { gl.depthMask(true); gl.clearDepth(1); }
      gl.clear(gl.COLOR_BUFFER_BIT | (depth ? gl.DEPTH_BUFFER_BIT : 0));
    }
    function clearTarget(item, rgba) {
      bindTarget(item);
      clear(item.width, item.height, rgba, Boolean(item.depthbuffer));
    }
    // Copies a whole target into another of any size.
    function copy(from, to) {
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, from.framebuffer);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, to.framebuffer);
      gl.blitFramebuffer(0, 0, from.width, from.height, 0, 0, to.width, to.height, gl.COLOR_BUFFER_BIT, gl.LINEAR);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
    }

    // Wallpaper Engine's blending names: normal (none), translucent, additive.
    function blending(mode) {
      switch (String(mode || 'normal').toLowerCase()) {
        case 'translucent':
          gl.enable(gl.BLEND);
          gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
          break;
        case 'additive':
          gl.enable(gl.BLEND);
          gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE, gl.ZERO, gl.ONE);
          break;
        case 'normal-over':
          gl.enable(gl.BLEND);
          gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
          break;
        default:
          gl.disable(gl.BLEND);
      }
    }

    // Draws a quad: four corners (x, y) with their texture coordinates (u, v), in strip order.
    function draw(programInfo, corners) {
      const data = new Float32Array(corners.length * 5);
      corners.forEach(([x, y, u, v], i) => data.set([x, y, 0, u, v], i * 5));
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, quad);
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STREAM_DRAW);
      for (let i = 0; i < 4; i++) gl.disableVertexAttribArray(i);
      if (programInfo.position >= 0) {
        gl.enableVertexAttribArray(programInfo.position);
        gl.vertexAttribPointer(programInfo.position, 3, gl.FLOAT, false, 20, 0);
      }
      if (programInfo.texCoord >= 0) {
        gl.enableVertexAttribArray(programInfo.texCoord);
        gl.vertexAttribPointer(programInfo.texCoord, 2, gl.FLOAT, false, 20, 12);
      }
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, corners.length);
    }

    // Binds textures to their units: `list[i]` goes to g_Texture{i}.
    function bindTextures(programInfo, list) {
      list.forEach((item, unit) => {
        const info = programInfo.uniforms[`g_Texture${unit}`];
        gl.activeTexture(gl.TEXTURE0 + unit);
        gl.bindTexture(gl.TEXTURE_2D, item?.object ?? blank.object);
        if (info) gl.uniform1i(info.location, unit);
      });
      for (const [name, info] of Object.entries(programInfo.uniforms)) {
        const unit = /^g_Texture(\d+)$/.exec(name)?.[1];
        if (unit != null && Number(unit) >= list.length && SAMPLERS.has(info.type)) {
          gl.activeTexture(gl.TEXTURE0 + Number(unit));
          gl.bindTexture(gl.TEXTURE_2D, blank.object);
          gl.uniform1i(info.location, Number(unit));
        }
      }
    }

    const blank = texture(1, 1, new Uint8Array([0, 0, 0, 0]), 2);
    const composite = program(COMPOSITE_VS, COMPOSITE_FS);
    const screen = program(SCREEN_VS, SCREEN_FS);

    // Draws a texture with a matrix (a_Position in the matrix's space), a color and a blending.
    function drawComposite(item, matrix, corners, color, brightness, mode) {
      gl.useProgram(composite.object);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, item.object);
      gl.uniform1i(composite.uniforms.u_Texture.location, 0);
      gl.uniformMatrix4fv(composite.uniforms.u_Matrix.location, false, matrix);
      gl.uniform4fv(composite.uniforms.u_Color.location, color);
      gl.uniform1f(composite.uniforms.u_Brightness.location, brightness);
      blending(mode);
      draw(composite, corners);
    }

    // Particles: `rows` holds `count` rows of 16 numbers (see particles.js); `matrix` takes the
    // system's units to the target; `ratio` is the texture's height over its width.
    const particle = program(PARTICLE_VS, PARTICLE_FS);
    const particleVao = gl.createVertexArray();
    const particleCorners = gl.createBuffer();
    const particleRows = gl.createBuffer();
    {
      gl.bindVertexArray(particleVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, particleCorners);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-0.5, -0.5, 0.5, -0.5, -0.5, 0.5, 0.5, 0.5]), gl.STATIC_DRAW);
      const corner = gl.getAttribLocation(particle.object, 'a_Corner');
      gl.enableVertexAttribArray(corner);
      gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, particleRows);
      ['a_PositionSize', 'a_RotationColor', 'a_AlphaFrame', 'a_FrameTrail'].forEach((name, i) => {
        const location = gl.getAttribLocation(particle.object, name);
        if (location < 0) return;
        gl.enableVertexAttribArray(location);
        gl.vertexAttribPointer(location, 4, gl.FLOAT, false, 64, i * 16);
        gl.vertexAttribDivisor(location, 1);
      });
      gl.bindVertexArray(vao);
    }
    // `right` and `up` are the screen's directions in the system's units (in a 3D scene particles face
    // the camera).
    function drawParticles(item, matrix, rows, count, mode, overbright = 1, ratio = 1, format = 0, right = [1, 0, 0], up = [0, 1, 0]) {
      if (!count) return;
      gl.useProgram(particle.object);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, item?.object ?? white.object);
      gl.uniform1i(particle.uniforms.u_Texture.location, 0);
      gl.uniformMatrix4fv(particle.uniforms.u_Matrix.location, false, matrix);
      gl.uniform1f(particle.uniforms.u_Overbright.location, overbright);
      gl.uniform1f(particle.uniforms.u_Ratio.location, ratio);
      gl.uniform1i(particle.uniforms.u_Format.location, format);
      gl.uniform3fv(particle.uniforms.u_Right.location, right);
      gl.uniform3fv(particle.uniforms.u_Up.location, up);
      blending(mode === 'additive' ? 'additive' : 'translucent');
      gl.bindVertexArray(particleVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, particleRows);
      gl.bufferData(gl.ARRAY_BUFFER, rows.subarray(0, count * 16), gl.STREAM_DRAW);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
      gl.bindVertexArray(vao);
    }
    const white = texture(1, 1, new Uint8Array([255, 255, 255, 255]), 2);

    // ---- 3D models ----
    // A mesh on the graphics card: its vertices (with their layout, see models.js) and triangles.
    function mesh(vertices, layout, stride, indices) {
      const vertexBuffer = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vertexBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STATIC_DRAW);
      const indexBuffer = gl.createBuffer();
      gl.bindVertexArray(meshVao);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.STATIC_DRAW);
      gl.bindVertexArray(vao);
      return { vertexBuffer, indexBuffer, layout, stride, count: indices.length };
    }
    function releaseMesh(item) {
      if (!item) return;
      gl.deleteBuffer(item.vertexBuffer);
      gl.deleteBuffer(item.indexBuffer);
    }
    // New vertices for a mesh that moves every frame (a puppet), with the same layout.
    function updateMesh(item, vertices) {
      gl.bindBuffer(gl.ARRAY_BUFFER, item.vertexBuffer);
      gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.DYNAMIC_DRAW);
    }
    const meshVao = gl.createVertexArray();
    function attribute(programInfo, name) {
      if (!programInfo.attributes.has(name)) programInfo.attributes.set(name, gl.getAttribLocation(programInfo.object, name));
      return programInfo.attributes.get(name);
    }
    // Draws a mesh with a program whose uniforms and textures are already set. `state` holds
    // Wallpaper Engine's depthtest, depthwrite and cullmode ("normal" hides back faces, "nocull"), and
    // `mirrored` for a mesh seen in a mirror, whose faces turn the other way.
    function drawMesh(programInfo, item, state = {}) {
      gl.bindVertexArray(meshVao);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, item.indexBuffer);
      gl.bindBuffer(gl.ARRAY_BUFFER, item.vertexBuffer);
      const count = gl.getParameter(gl.MAX_VERTEX_ATTRIBS);
      for (let i = 0; i < Math.min(count, 16); i++) gl.disableVertexAttribArray(i);
      for (const part of item.layout) {
        // Bone indices are whole numbers, used only where the vertices are computed (puppets).
        if (part.integer) continue;
        const location = attribute(programInfo, part.name);
        if (location < 0) continue;
        gl.enableVertexAttribArray(location);
        gl.vertexAttribPointer(location, part.size, gl.FLOAT, false, item.stride * 4, part.offset * 4);
      }
      const on = value => !/^disabled$/i.test(String(value ?? 'enabled'));
      if (on(state.depthtest)) { gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL); } else gl.disable(gl.DEPTH_TEST);
      gl.depthMask(on(state.depthwrite));
      if (String(state.cullmode ?? 'normal').toLowerCase() === 'nocull') gl.disable(gl.CULL_FACE);
      else { gl.enable(gl.CULL_FACE); gl.cullFace(gl.BACK); gl.frontFace(state.mirrored ? gl.CCW : gl.CW); }
      gl.drawElements(gl.TRIANGLES, item.count, gl.UNSIGNED_SHORT, 0);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.CULL_FACE);
      gl.depthMask(true);
      gl.bindVertexArray(vao);
    }

    // ---- Shadows ----
    // A shadow map: how far from a light the nearest surface is, in each direction it shines.
    function shadowMap(size) {
      const object = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, object);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT24, size, size, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      const framebuffer = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, object, 0);
      gl.drawBuffers([gl.NONE]);
      gl.readBuffer(gl.NONE);
      const complete = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (!complete) {
        gl.deleteFramebuffer(framebuffer);
        gl.deleteTexture(object);
        throw new Error('this computer cannot draw shadow maps');
      }
      return { object, framebuffer, width: size, height: size };
    }
    const depthProgram = program(`#version 300 es
in vec3 a_Position;
uniform mat4 u_Matrix;
void main() {
  gl_Position = u_Matrix * vec4(a_Position, 1.0);
}`, `#version 300 es
precision mediump float;
void main() {}`);
    function clearShadow(item) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, item.framebuffer);
      gl.viewport(0, 0, item.width, item.height);
      gl.depthMask(true);
      gl.clearDepth(1);
      gl.clear(gl.DEPTH_BUFFER_BIT);
    }
    // Draws a mesh's depth into the shadow map bound by clearShadow, seen through `matrix`.
    function drawDepth(item, matrix) {
      gl.useProgram(depthProgram.object);
      gl.uniformMatrix4fv(depthProgram.uniforms.u_Matrix.location, false, matrix);
      gl.bindVertexArray(meshVao);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, item.indexBuffer);
      gl.bindBuffer(gl.ARRAY_BUFFER, item.vertexBuffer);
      const count = gl.getParameter(gl.MAX_VERTEX_ATTRIBS);
      for (let i = 0; i < Math.min(count, 16); i++) gl.disableVertexAttribArray(i);
      const part = item.layout.find(entry => entry.name === 'a_Position');
      const location = attribute(depthProgram, 'a_Position');
      if (part && location >= 0) {
        gl.enableVertexAttribArray(location);
        gl.vertexAttribPointer(location, part.size, gl.FLOAT, false, item.stride * 4, part.offset * 4);
      }
      gl.disable(gl.BLEND);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.disable(gl.CULL_FACE);
      // Pushed a little away from the light, the more the steeper it sees the surface, so that a
      // surface does not shade itself.
      gl.enable(gl.POLYGON_OFFSET_FILL);
      gl.polygonOffset(2, 4);
      gl.drawElements(gl.TRIANGLES, item.count, gl.UNSIGNED_SHORT, 0);
      gl.disable(gl.POLYGON_OFFSET_FILL);
      gl.disable(gl.DEPTH_TEST);
      gl.bindVertexArray(vao);
    }
    // Gives a program's `name` sampler the shadow map, on a unit of its own.
    const SHADOW_UNIT = 15;
    function bindShadow(programInfo, name, item) {
      const info = programInfo.uniforms[name];
      if (!info) return;
      gl.activeTexture(gl.TEXTURE0 + SHADOW_UNIT);
      gl.bindTexture(gl.TEXTURE_2D, item?.object ?? white.object);
      gl.uniform1i(info.location, SHADOW_UNIT);
    }

    // Bloom on `item` (a render target): its bright parts, blurred, added back on top of it.
    const brightPass = program(PASS_VS, BRIGHT_FS);
    const blurPass = program(PASS_VS, BLUR_FS);
    const FULL = [[-1, -1, 0, 0], [1, -1, 1, 0], [-1, 1, 0, 1], [1, 1, 1, 1]];
    let bloomTargets = null;
    const hdrBright = program(PASS_VS, HDR_BRIGHT_FS);
    let hdrLevels = [];
    function bloomHdr(item, { strength = 2, threshold = 1, feather = 0.1, iterations = 8, scatter = 1.619, tint = [1, 1, 1] } = {}) {
      const count = Math.max(1, Math.min(10, Math.round(iterations)));
      const sizes = [];
      for (let w = item.width / 2, h = item.height / 2; sizes.length < count && w >= 2 && h >= 2; w /= 2, h /= 2) {
        sizes.push([Math.max(1, Math.round(w)), Math.max(1, Math.round(h))]);
      }
      if (hdrLevels.length !== sizes.length || hdrLevels.some((level, n) => level[0].width !== sizes[n][0] || level[0].height !== sizes[n][1])) {
        hdrLevels.flat().forEach(release);
        hdrLevels = sizes.map(([w, h]) => [target(w, h, { hdr: true }), target(w, h, { hdr: true })]);
      }
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.CULL_FACE);
      gl.activeTexture(gl.TEXTURE0);
      // The bright parts at half size, then each level halved from the one before it.
      bindTarget(hdrLevels[0][0]);
      gl.useProgram(hdrBright.object);
      gl.bindTexture(gl.TEXTURE_2D, item.object);
      gl.uniform1i(hdrBright.uniforms.u_Texture.location, 0);
      gl.uniform2f(hdrBright.uniforms.u_Texel.location, 1 / item.width, 1 / item.height);
      gl.uniform1f(hdrBright.uniforms.u_Threshold.location, threshold);
      gl.uniform1f(hdrBright.uniforms.u_Feather.location, Math.max(0, feather));
      draw(hdrBright, FULL);
      const flat = [1, 0, 0, 0, 0, -1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
      const copyInto = (from, to, weight) => {
        bindTarget(to);
        gl.useProgram(composite.object);
        gl.bindTexture(gl.TEXTURE_2D, from.object);
        gl.uniform1i(composite.uniforms.u_Texture.location, 0);
        gl.uniformMatrix4fv(composite.uniforms.u_Matrix.location, false, flat);
        gl.uniform4fv(composite.uniforms.u_Color.location, [weight[0], weight[1], weight[2], 1]);
        gl.uniform1f(composite.uniforms.u_Brightness.location, 1);
        draw(composite, FULL);
      };
      for (let n = 1; n < hdrLevels.length; n++) copyInto(hdrLevels[n - 1][0], hdrLevels[n][0], [1, 1, 1]);
      gl.useProgram(blurPass.object);
      gl.uniform1i(blurPass.uniforms.u_Texture.location, 0);
      for (const [a, b] of hdrLevels) {
        for (const [from, to, step] of [[a, b, [1 / a.width, 0]], [b, a, [0, 1 / a.height]]]) {
          bindTarget(to);
          gl.useProgram(blurPass.object);
          gl.bindTexture(gl.TEXTURE_2D, from.object);
          gl.uniform2fv(blurPass.uniforms.u_Step.location, step);
          draw(blurPass, FULL);
        }
      }
      // From the smallest up: each level adds the wider glow below it, weighted by the scatter.
      gl.enable(gl.BLEND);
      gl.blendFuncSeparate(gl.ONE, gl.ONE, gl.ZERO, gl.ONE);
      const wide = Math.max(0, scatter) / 2;
      for (let n = hdrLevels.length - 1; n > 0; n--) copyInto(hdrLevels[n][0], hdrLevels[n - 1][0], [wide, wide, wide]);
      let total = 0;
      for (let n = 0; n < hdrLevels.length; n++) total += wide ** n;
      copyInto(hdrLevels[0][0], item, tint.map(value => value * strength / Math.max(1, total)));
      gl.disable(gl.BLEND);
    }
    function bloom(item, { strength = 2, threshold = 0.65, tint = [1, 1, 1] } = {}) {
      const width = Math.max(1, Math.round(item.width / 4)), height = Math.max(1, Math.round(item.height / 4));
      if (bloomTargets?.[0].width !== width || bloomTargets?.[0].height !== height) {
        bloomTargets?.forEach(release);
        bloomTargets = [target(width, height), target(width, height)];
      }
      const [a, b] = bloomTargets;
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.CULL_FACE);
      gl.activeTexture(gl.TEXTURE0);
      bindTarget(a);
      gl.useProgram(brightPass.object);
      gl.bindTexture(gl.TEXTURE_2D, item.object);
      gl.uniform1i(brightPass.uniforms.u_Texture.location, 0);
      gl.uniform2f(brightPass.uniforms.u_Texel.location, 1 / item.width, 1 / item.height);
      gl.uniform1f(brightPass.uniforms.u_Strength.location, strength);
      gl.uniform1f(brightPass.uniforms.u_Threshold.location, threshold);
      gl.uniform3fv(brightPass.uniforms.u_Tint.location, tint);
      draw(brightPass, FULL);
      gl.useProgram(blurPass.object);
      gl.uniform1i(blurPass.uniforms.u_Texture.location, 0);
      for (const [from, to, step] of [[a, b, [1 / width, 0]], [b, a, [0, 1 / height]]]) {
        bindTarget(to);
        gl.bindTexture(gl.TEXTURE_2D, from.object);
        gl.uniform2fv(blurPass.uniforms.u_Step.location, step);
        draw(blurPass, FULL);
      }
      bindTarget(item);
      gl.enable(gl.BLEND);
      gl.blendFuncSeparate(gl.ONE, gl.ONE, gl.ZERO, gl.ONE);
      gl.useProgram(composite.object);
      gl.bindTexture(gl.TEXTURE_2D, a.object);
      gl.uniform1i(composite.uniforms.u_Texture.location, 0);
      gl.uniformMatrix4fv(composite.uniforms.u_Matrix.location, false, [1, 0, 0, 0, 0, -1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
      gl.uniform4fv(composite.uniforms.u_Color.location, [1, 1, 1, 1]);
      gl.uniform1f(composite.uniforms.u_Brightness.location, 1);
      draw(composite, FULL);
      gl.disable(gl.BLEND);
    }

    // The scene target on the canvas, cropped to cover it.
    function present(item) {
      const width = canvas.width, height = canvas.height;
      bindTarget(null);
      gl.disable(gl.BLEND);
      const sceneRatio = item.width / item.height, screenRatio = width / height;
      let crop = [0, 0, 1, 1];
      if (screenRatio > sceneRatio) { const h = sceneRatio / screenRatio; crop = [0, (1 - h) / 2, 1, h]; }
      else if (screenRatio < sceneRatio) { const w = screenRatio / sceneRatio; crop = [(1 - w) / 2, 0, w, 1]; }
      gl.useProgram(screen.object);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, item.object);
      gl.uniform1i(screen.uniforms.u_Texture.location, 0);
      gl.uniform4fv(screen.uniforms.u_Crop.location, crop);
      draw(screen, [[-1, -1, 0, 0], [1, -1, 0, 0], [-1, 1, 0, 0], [1, 1, 0, 0]]);
    }

    return {
      gl, maxSize, program, setUniform, texture, update, target, mipmap, release, bindTarget, clearTarget, copy,
      blending, draw, bindTextures, drawComposite, drawParticles, mesh, updateMesh, releaseMesh, drawMesh, bloom, bloomHdr, present, blank, shadowMap, clearShadow, drawDepth, bindShadow,
      lost: () => gl.isContextLost(),
    };
  }

  scene.createRenderer = createRenderer;
})();
