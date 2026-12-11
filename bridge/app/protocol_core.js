'use strict';

const crypto = require('node:crypto');
const fs = require('node:fs');
const net = require('node:net');
const path = require('node:path');
const zlib = require('node:zlib');
const protobuf = require('protobufjs');

const BLOAT_EXCLUSIONS = Object.freeze([
  'lynx.dll',
  'lynx_core.js',
  'aisdk',
  'AISDK_Client.node',
  'ggml-vulkan.dll',
  'onnxruntime.dll',
  'libeffect',
  'effect.dll',
  'static',
  'locales',
  'plugins',
  'live_interaction_sdk_rs_nodejs',
  'tt_crash_reporter.exe',
  'parfait_crash_handler.exe',
]);

const PROTO_TO_OBJECT_OPTS = {
  longs: String,
  defaults: true,
  arrays: false,
  objects: false,
  oneofs: false,
};

// Provenance: TikTok LIVE Studio 1.41.2 resources/app/electron/main-bundle.js (s8i.default_encoder_configs + rule_based_encoder_configs)
const DEFAULT_VIDEO_ENCODER_CONFIGS = Object.freeze({
  ByteVC0: Object.freeze({ b_frames: 0, key_sec: 2, preset: 'superfast', rate_control: 'ABR' }),
  ByteVC1: Object.freeze({ b_frames: 3, key_sec: 2, preset: 'ultrafast', rate_control: 'ABR' }),
  H264_QSV: Object.freeze({ b_frames: 3, key_sec: 2, rate_control: 'AVBR' }),
  H264_QSV_EX: Object.freeze({ b_frames: 0, key_sec: 2, rate_control: 'AVBR' }),
  HEVC_QSV: Object.freeze({ b_frames: 3, key_sec: 2, rate_control: 'VBR' }),
  HEVC_QSV_EX: Object.freeze({ b_frames: 3, key_sec: 2, rate_control: 'VBR' }),
  // Low-latency zero-CUDA-contention NVENC profile: lookahead=0 & temporal_aq=false keep
  // CUDA shader cores 100% free for heavy games/shaders; b_frames=0 + CBR + 1s keyframe eliminate
  // reorder delay and halve packet-loss / resync recovery time.
  H264_NVENC: Object.freeze({
    b_frames: 0,
    key_sec: 1,
    preset: 'p2',
    rate_control: 'CBR',
    lookahead: 0,
    temporal_aq: false,
  }),
  H264_NVENC_EX: Object.freeze({
    b_frames: 0,
    key_sec: 1,
    preset: 'p2',
    rate_control: 'CBR',
    lookahead: 0,
    temporal_aq: false,
  }),
  H264_AMF: Object.freeze({ b_frames: 0, key_sec: 2, preset: 'quality', rate_control: 'VBR' }),
  H264_AMF_EX: Object.freeze({
    b_frames: 2,
    key_sec: 2,
    preset: 'quality',
    rate_control: 'VBR_PEAK',
  }),
  HEVC_NVENC: Object.freeze({
    b_frames: 0,
    key_sec: 1,
    preset: 'p2',
    rate_control: 'CBR',
    temporal_aq: false,
    lookahead: 0,
  }),
  HEVC_NVENC_EX: Object.freeze({
    b_frames: 0,
    key_sec: 1,
    preset: 'p2',
    rate_control: 'CBR',
    temporal_aq: false,
    lookahead: 0,
  }),
  HEVC_AMF: Object.freeze({ b_frames: 0, key_sec: 2, preset: 'quality', rate_control: 'CBR' }),
  HEVC_AMF_EX: Object.freeze({
    b_frames: 2,
    key_sec: 2,
    preset: 'quality',
    rate_control: 'VBR_PEAK',
  }),
  H264_HW: Object.freeze({ b_frames: 0, key_sec: 2, preset: 'ultrafast', rate_control: 'ABR' }),
  H265_HW: Object.freeze({ b_frames: 0, key_sec: 2, preset: 'ultrafast', rate_control: 'ABR' }),
  H264_SW: Object.freeze({ b_frames: 0, key_sec: 2, preset: 'superfast', rate_control: 'ABR' }),
  H265_SW: Object.freeze({ b_frames: 3, key_sec: 2, preset: 'ultrafast', rate_control: 'ABR' }),
});

// H264_QSV_EX is marked disable:true in TikTok LIVE Studio 1.41.2 s8i.default_encoder_configs
const DISABLED_VIDEO_ENCODERS = new Set(['H264_QSV_EX']);

const H264_ENCODER_PRIORITY = Object.freeze([
  'H264_NVENC_EX',
  'H264_NVENC',
  'H264_QSV',
  'H264_AMF_EX',
  'H264_AMF',
  'H264_HW',
  'ByteVC0',
  'H264_SW',
  'HEVC_NVENC_EX',
  'HEVC_NVENC',
  'HEVC_QSV',
  'HEVC_AMF_EX',
  'HEVC_AMF',
  'ByteVC1',
  'H265_SW',
]);

const HEVC_ENCODER_PRIORITY = Object.freeze([
  'HEVC_NVENC_EX',
  'HEVC_NVENC',
  'HEVC_QSV',
  'HEVC_QSV_EX',
  'HEVC_AMF_EX',
  'HEVC_AMF',
  'H265_HW',
  'ByteVC1',
  'H265_SW',
]);

const SOFTWARE_ENCODER_PRIORITY = Object.freeze(['ByteVC0', 'H264_SW', 'ByteVC1', 'H265_SW']);

// Provenance: mediasdk_proto.json ls_state.STREAM_OUTPUT_ACTION & ls_state.STREAM_OUTPUT_CODE
const STREAM_OUTPUT_ACTION = Object.freeze({
  OUTPUT_ACTION_UNDEFINED: 0,
  OUTPUT_ACTION_CONNECTING: 1,
  OUTPUT_ACTION_CONNECTED: 2,
  OUTPUT_ACTION_DISCONNECTING: 3,
  OUTPUT_ACTION_DISCONNECTED: 4,
  OUTPUT_ACTION_RECONNECTING: 5,
  OUTPUT_ACTION_ENCODE_FAILED: 6,
  OUTPUT_ACTION_FIRST_FRAME: 13,
  OUTPUT_ACTION_OPTIMIZE_IP: 14,
  OUTPUT_ACTION_EVENT_TRACK: 17,
  OUTPUT_ACTION_TRANSMIT_PULL_ERROR: 18,
  OUTPUT_ACTION_TRANSMIT_NO_AUDIO_STREAM: 19,
  OUTPUT_ACTION_TRANSMIT_NO_VIDEO_STREAM: 20,
  OUTPUT_ACTION_TRANSMIT_AUDIO_VOLUME: 21,
  OUTPUT_ACTION_FALLBACK: 24,
  OUTPUT_ACTION_FALLBACK_SUCCESS: 29,
});

const STREAM_OUTPUT_ACTION_NAMES = Object.freeze(
  Object.fromEntries(Object.entries(STREAM_OUTPUT_ACTION).map(([k, v]) => [v, k]))
);

const STREAM_OUTPUT_CODE = Object.freeze({
  OUTPUT_SUCCESS: 0,
  OUTPUT_BAD_PATH: 1,
  OUTPUT_CONNECT_FAILED: 2,
  OUTPUT_INVALID_STREAM: 3,
  OUTPUT_DISCONNECTED: 4,
  OUTPUT_INVALID_VIDEO_CODEC: 5,
  OUTPUT_INVALID_PARAMETER: 6,
  OUTPUT_INVALID_CALL: 7,
  OUTPUT_UNSUPPORTED_FORMAT: 8,
  OUTPUT_FAILED: 9,
  OUTPUT_VIDEO_ENCODE_ERROR: 10,
  OUTPUT_MANUAL_RECONNECTION: 11,
  OUTPUT_CONNECT_RTMPS_FAILED: 12,
  OUTPUT_CONNECT_RTMPS_FAILED_CERT_VERIFY: 13,
  OUTPUT_CONNECT_DNS_ERROR: 14,
  OUTPUT_RECONNECT_OVERFLOW: 15,
  OUTPUT_INVALID_AUDIO_CODEC: 16,
});

const STREAM_OUTPUT_CODE_NAMES = Object.freeze(
  Object.fromEntries(Object.entries(STREAM_OUTPUT_CODE).map(([k, v]) => [v, k]))
);

const IMMEDIATE_FATAL_STREAM_CODES = new Set([
  STREAM_OUTPUT_CODE.OUTPUT_BAD_PATH,
  STREAM_OUTPUT_CODE.OUTPUT_INVALID_STREAM,
  STREAM_OUTPUT_CODE.OUTPUT_INVALID_VIDEO_CODEC,
  STREAM_OUTPUT_CODE.OUTPUT_INVALID_PARAMETER,
  STREAM_OUTPUT_CODE.OUTPUT_INVALID_CALL,
  STREAM_OUTPUT_CODE.OUTPUT_UNSUPPORTED_FORMAT,
  STREAM_OUTPUT_CODE.OUTPUT_FAILED,
  STREAM_OUTPUT_CODE.OUTPUT_VIDEO_ENCODE_ERROR,
  STREAM_OUTPUT_CODE.OUTPUT_RECONNECT_OVERFLOW,
  STREAM_OUTPUT_CODE.OUTPUT_INVALID_AUDIO_CODEC,
]);

const CONNECT_FAILURE_STREAM_CODES = new Set([
  STREAM_OUTPUT_CODE.OUTPUT_CONNECT_FAILED,
  STREAM_OUTPUT_CODE.OUTPUT_CONNECT_RTMPS_FAILED,
  STREAM_OUTPUT_CODE.OUTPUT_CONNECT_RTMPS_FAILED_CERT_VERIFY,
  STREAM_OUTPUT_CODE.OUTPUT_CONNECT_DNS_ERROR,
]);

// Provenance: MediaSDK_Server.exe (1.41.2 / LSNative 1.41.4) binary verification:
// - Layout::EnumAudioENC (file offset 7886224) emits legacy strings ["FAAC", "FFMEPG_AAC"].
// - MediaSDKControllerImplV2::MapStartStreamParam (file offset 7691960) maps:
//     "FDK_AAC"    -> "FDKAACAudioEncoderSource"
//     "FFMPEG_AAC" -> "FFmpegAACAudioEncoderSource"
//     "LYRAX_OPUS" -> "LyraxOpusAudioEncoderSource"
//   Passing raw "FAAC", "FFMEPG_AAC", or "aac" misses the C++ map and sets name:"", failing with
//   OUTPUT_INVALID_AUDIO_CODEC (code 16 / stream_director error 3).
const AUDIO_ENCODER_ENUM_NORMALIZATION = Object.freeze({
  FAAC: 'FDK_AAC',
  FDK_AAC: 'FDK_AAC',
  'FDK-AAC': 'FDK_AAC',
  FDKAACAUDIOENCODERSOURCE: 'FDK_AAC',
  FFMEPG_AAC: 'FFMPEG_AAC',
  FFMPEG_AAC: 'FFMPEG_AAC',
  FFMPEGAACAUDIOENCODERSOURCE: 'FFMPEG_AAC',
  LYRAX_OPUS: 'LYRAX_OPUS',
});

function normalizeEnumeratedAudioEncoders(enumeratedAudioEncoders) {
  if (!Array.isArray(enumeratedAudioEncoders)) return [];
  const out = [];
  const seen = new Set();
  for (const raw of enumeratedAudioEncoders) {
    const cleaned = String(raw || '').trim();
    if (!cleaned) continue;
    const mapped = AUDIO_ENCODER_ENUM_NORMALIZATION[cleaned.toUpperCase()] || cleaned;
    if (!seen.has(mapped)) {
      seen.add(mapped);
      out.push(mapped);
    }
  }
  return out;
}

function normalizeVideoCodecLabel(rawCodec, encoderName) {
  const s = String(rawCodec || '');
  if (s === '\u0001' || s === '1' || /^hevc|h265/i.test(s.trim())) {
    return 'hevc';
  }
  if (s === '\u0000' || s === '0' || /^h264|avc/i.test(s.trim())) {
    return 'h264';
  }
  const stripped = s.replace(/[\x00-\x1F\x7F]+/g, '').trim();
  if (stripped) return stripped;
  return /HEVC|H265|ByteVC1/i.test(String(encoderName || '')) ? 'hevc' : 'h264';
}

function resolveAudioEncoder(enumeratedAudioEncoders, requestedName, requestedBitrateKbps = 160) {
  const list = normalizeEnumeratedAudioEncoders(enumeratedAudioEncoders);
  const reqRaw = String(requestedName || '').trim();
  const reqMapped = reqRaw
    ? AUDIO_ENCODER_ENUM_NORMALIZATION[reqRaw.toUpperCase()] || reqRaw
    : '';
  const reqUpper = reqMapped.toUpperCase();
  const bitrate = Math.max(32, Math.round(Number(requestedBitrateKbps) || 160));

  let codecName = '';
  if (reqMapped && reqUpper !== 'AUTO' && reqUpper !== 'AAC') {
    const exact = list.find((item) => item === reqMapped);
    const ci = list.find((item) => item.toUpperCase() === reqUpper);
    if (exact) {
      codecName = exact;
    } else if (ci) {
      codecName = ci;
    } else if (reqMapped === 'FDK_AAC' || reqMapped === 'FFMPEG_AAC') {
      codecName = reqMapped;
    }
  }

  if (!codecName) {
    if (list.includes('FDK_AAC')) {
      codecName = 'FDK_AAC';
    } else if (list.includes('FFMPEG_AAC')) {
      codecName = 'FFMPEG_AAC';
    } else if (list.length > 0) {
      codecName = list[0];
    } else {
      codecName = 'FDK_AAC';
    }
  }

  return { codecName, bitrate };
}

function resolveVideoEncoder(enumeratedVideoEncoders, requestedName, requestedBitrateKbps = 6000) {
  const rawList = Array.isArray(enumeratedVideoEncoders)
    ? enumeratedVideoEncoders
        .map((item) => {
          if (typeof item === 'string') {
            const trimmed = item.trim();
            return {
              name: trimmed,
              codec: normalizeVideoCodecLabel('', trimmed),
              hardware: !/^ByteVC|_SW$/i.test(trimmed),
            };
          }
          if (!item || typeof item !== 'object') return null;
          const name = String(item.name || '').trim();
          if (!name) return null;
          return {
            name,
            codec: normalizeVideoCodecLabel(item.codec, name),
            hardware: Boolean(item.hardware),
          };
        })
        .filter(Boolean)
    : [];

  const enabledList = rawList.filter((item) => !DISABLED_VIDEO_ENCODERS.has(item.name));
  const list = enabledList.length > 0 ? enabledList : rawList;
  const bitrate = Math.max(300, Math.round(Number(requestedBitrateKbps) || 6000));

  const findByName = (candidate) => {
    if (!candidate) return null;
    const upper = candidate.toUpperCase();
    return (
      list.find((item) => item.name === candidate) ||
      list.find((item) => item.name.toUpperCase() === upper) ||
      null
    );
  };

  const pickFromPriority = (priorityNames) => {
    for (const name of priorityNames) {
      const hit = findByName(name);
      if (hit) return hit;
    }
    return null;
  };

  const req = String(requestedName || '').trim();
  const reqUpper = req.toUpperCase();
  let chosen = null;

  if (!req || reqUpper === 'AUTO' || reqUpper === 'DEFAULT' || reqUpper === 'H264' || reqUpper === 'AVC') {
    chosen = pickFromPriority(H264_ENCODER_PRIORITY);
  } else if (reqUpper === 'HEVC' || reqUpper === 'H265') {
    chosen = pickFromPriority(HEVC_ENCODER_PRIORITY) || pickFromPriority(H264_ENCODER_PRIORITY);
  } else if (reqUpper === 'SOFTWARE' || reqUpper === 'SOFT' || reqUpper === 'CPU' || reqUpper === 'X264') {
    chosen = pickFromPriority(SOFTWARE_ENCODER_PRIORITY) || pickFromPriority(H264_ENCODER_PRIORITY);
  } else if (reqUpper === 'NVENC') {
    chosen =
      pickFromPriority(['H264_NVENC_EX', 'H264_NVENC', 'HEVC_NVENC_EX', 'HEVC_NVENC']) ||
      pickFromPriority(H264_ENCODER_PRIORITY);
  } else if (reqUpper === 'QSV' || reqUpper === 'INTEL') {
    chosen =
      pickFromPriority(['H264_QSV', 'HEVC_QSV']) || pickFromPriority(H264_ENCODER_PRIORITY);
  } else if (reqUpper === 'AMF' || reqUpper === 'AMD') {
    chosen =
      pickFromPriority(['H264_AMF_EX', 'H264_AMF', 'HEVC_AMF_EX', 'HEVC_AMF']) ||
      pickFromPriority(H264_ENCODER_PRIORITY);
  } else {
    chosen = findByName(req);
    if (!chosen && !reqUpper.endsWith('_EX') && !DISABLED_VIDEO_ENCODERS.has(`${reqUpper}_EX`)) {
      chosen = findByName(`${req}_EX`);
    }
    if (!chosen && reqUpper.endsWith('_EX')) {
      chosen = findByName(req.slice(0, -3));
    }
    if (!chosen) {
      chosen = pickFromPriority(H264_ENCODER_PRIORITY);
    }
  }

  if (!chosen && list.length > 0) {
    chosen = list[0];
  }

  const codecName = chosen ? chosen.name : 'ByteVC0';
  const baseKey = codecName.replace(/_EX$/, '');
  const encodeParam =
    DEFAULT_VIDEO_ENCODER_CONFIGS[codecName] ||
    DEFAULT_VIDEO_ENCODER_CONFIGS[baseKey] ||
    DEFAULT_VIDEO_ENCODER_CONFIGS.ByteVC0;

  return {
    codecName,
    bitrate,
    codecParamJson: JSON.stringify(encodeParam),
    hardware: chosen ? Boolean(chosen.hardware) : false,
    codec: chosen ? String(chosen.codec || '') : '',
  };
}

function normalizeStartStreamConfig(params = {}, resolvedVideoCodec, resolvedAudioCodec) {
  const rawInput =
    typeof params.streamConfigJson === 'string'
      ? JSON.parse(params.streamConfigJson)
      : params.streamConfig && typeof params.streamConfig === 'object'
        ? params.streamConfig
        : {};

  const streamCfg = JSON.parse(JSON.stringify(rawInput));
  const width = Number(params.width) || 1920;
  const height = Number(params.height) || 1080;
  const isPortrait =
    typeof params.isPortrait === 'boolean' ? params.isPortrait : height > width;
  const topicType =
    params.isGameTopic !== undefined
      ? params.isGameTopic === false
        ? 0
        : 1
      : streamCfg.topicType === 0
        ? 0
        : 1;

  const videoBitrate =
    Number(params.bitrateKbps) ||
    Number(streamCfg.videoCodec && streamCfg.videoCodec.bitrate) ||
    (resolvedVideoCodec && resolvedVideoCodec.bitrate) ||
    6000;
  const audioBitrate =
    Number(params.audioBitrateKbps) ||
    Number(streamCfg.audioCodec && streamCfg.audioCodec.bitrate) ||
    (resolvedAudioCodec && resolvedAudioCodec.bitrate) ||
    160;

  const videoCodecName =
    (resolvedVideoCodec && resolvedVideoCodec.codecName) ||
    (streamCfg.videoCodec && streamCfg.videoCodec.codecName) ||
    'ByteVC0';
  const videoCodecParamJson =
    (resolvedVideoCodec && resolvedVideoCodec.codecParamJson) ||
    (streamCfg.videoCodec && streamCfg.videoCodec.codecParamJson) ||
    JSON.stringify(
      DEFAULT_VIDEO_ENCODER_CONFIGS[videoCodecName] || DEFAULT_VIDEO_ENCODER_CONFIGS.ByteVC0
    );
  const audioCodecName =
    (resolvedAudioCodec && resolvedAudioCodec.codecName) ||
    (streamCfg.audioCodec && streamCfg.audioCodec.codecName) ||
    'FDK_AAC';

  streamCfg.videoModelId = 0;
  streamCfg.codecId = String(streamCfg.codecId || 'VIDEO_CODEC_ID_0');
  streamCfg.audioTrack = Number(streamCfg.audioTrack) > 0 ? Number(streamCfg.audioTrack) : 1;
  streamCfg.flvMetadataOrientation = isPortrait ? 'vertical' : 'horizontal';
  streamCfg.topicType = topicType;

  streamCfg.videoCodec = {
    codecName: videoCodecName,
    bitrate: Math.max(300, Math.round(videoBitrate)),
    codecParamJson: videoCodecParamJson,
  };

  streamCfg.audioCodec = {
    codecName: audioCodecName,
    bitrate: Math.max(32, Math.round(audioBitrate)),
  };

  // Use ABR_SENSITIVE (2) with a wider 30% minimum bitrate floor so MediaSDK sheds bitrate
  // rapidly during signal dips before TCP/FLV send queues accumulate multi-second delay.
  const floorBitrate = Math.max(400, Math.round(streamCfg.videoCodec.bitrate * 0.3));
  if (!streamCfg.strategy || typeof streamCfg.strategy !== 'object') {
    streamCfg.strategy = {
      strategy: 2, // ABR_SENSITIVE
      minBitrate: floorBitrate,
      offset: 0,
    };
  } else {
    const curStrat = Number(streamCfg.strategy.strategy);
    if (!Number.isFinite(curStrat) || curStrat <= 1) {
      streamCfg.strategy.strategy = 2; // ABR_SENSITIVE
    }
    const curMin = Number(streamCfg.strategy.minBitrate);
    if (!Number.isFinite(curMin) || curMin <= 0 || curMin > floorBitrate) {
      streamCfg.strategy.minBitrate = floorBitrate;
    }
    if (!Number.isFinite(Number(streamCfg.strategy.offset))) {
      streamCfg.strategy.offset = 0;
    }
  }

  if (streamCfg.streamInfo && typeof streamCfg.streamInfo === 'object') {
    if (params.roomId && !streamCfg.streamInfo.cipher) {
      streamCfg.streamInfo.cipher = String(params.roomId);
    }
    if (params.rtpTokenMap && !streamCfg.streamInfo.rtpTokenMap) {
      streamCfg.streamInfo.rtpTokenMap =
        typeof params.rtpTokenMap === 'string'
          ? params.rtpTokenMap
          : JSON.stringify(params.rtpTokenMap);
    }
  }

  if (streamCfg.fallbackStreamInfo == null) {
    delete streamCfg.fallbackStreamInfo;
  }
  if (streamCfg.audioSubTrack == null) {
    delete streamCfg.audioSubTrack;
  }

  return streamCfg;
}

function classifyStreamEvent(evt = {}) {
  const action = Number(evt.action) || 0;
  const code = Number(evt.code) || 0;
  const extra = String(evt.extra || '').trim();
  const fallbackType = Number(evt.fallbackType) || 0;
  const actionName = STREAM_OUTPUT_ACTION_NAMES[action] || `ACTION_${action}`;
  const codeName = STREAM_OUTPUT_CODE_NAMES[code] || `CODE_${code}`;
  const detailSuffix = extra ? `: ${extra}` : '';

  if (action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_ENCODE_FAILED) {
    return {
      status: 'error',
      isFatal: true,
      action,
      code,
      actionName,
      codeName,
      errorMessage: `MediaSDK encoder failed (${codeName}${detailSuffix})`,
    };
  }

  if (IMMEDIATE_FATAL_STREAM_CODES.has(code)) {
    return {
      status: 'error',
      isFatal: true,
      action,
      code,
      actionName,
      codeName,
      errorMessage: `MediaSDK stream failed (${codeName}${detailSuffix})`,
    };
  }

  if (CONNECT_FAILURE_STREAM_CODES.has(code)) {
    const isTryingFallback =
      action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_FALLBACK ||
      action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_RECONNECTING ||
      (fallbackType > 0 && action !== STREAM_OUTPUT_ACTION.OUTPUT_ACTION_DISCONNECTED);
    if (isTryingFallback) {
      return {
        status: 'reconnecting',
        isFatal: false,
        action,
        code,
        actionName,
        codeName,
        errorMessage: null,
      };
    }
    return {
      status: 'error',
      isFatal: true,
      action,
      code,
      actionName,
      codeName,
      errorMessage: `MediaSDK ingest connection failed (${codeName}${detailSuffix})`,
    };
  }

  if (
    action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_CONNECTED ||
    action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_FIRST_FRAME ||
    action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_FALLBACK_SUCCESS
  ) {
    return {
      status: 'connected',
      isFatal: false,
      action,
      code,
      actionName,
      codeName,
      errorMessage: null,
    };
  }

  if (action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_DISCONNECTED) {
    if (code !== STREAM_OUTPUT_CODE.OUTPUT_SUCCESS && code !== STREAM_OUTPUT_CODE.OUTPUT_DISCONNECTED) {
      return {
        status: 'error',
        isFatal: true,
        action,
        code,
        actionName,
        codeName,
        errorMessage: `MediaSDK stream disconnected (${codeName}${detailSuffix})`,
      };
    }
    return {
      status: 'disconnected',
      isFatal: false,
      action,
      code,
      actionName,
      codeName,
      errorMessage: null,
    };
  }

  if (
    action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_CONNECTING ||
    action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_RECONNECTING ||
    action === STREAM_OUTPUT_ACTION.OUTPUT_ACTION_FALLBACK
  ) {
    return {
      status: 'connecting',
      isFatal: false,
      action,
      code,
      actionName,
      codeName,
      errorMessage: null,
    };
  }

  return {
    status: 'info',
    isFatal: false,
    action,
    code,
    actionName,
    codeName,
    errorMessage: null,
  };
}

const DEFAULT_AUDIO_DEVICE_ID = 'default';

// Provenance: TikTok LIVE Studio 1.41.2 main-bundle.js getAllAppOutputsDevices() + studio-lite self-exclusion
const SELF_AUDIO_EXCLUSION_EXES = new Set([
  'tiktok live studio.exe',
  'mediasdk_server.exe',
  'electron.exe',
  'tiktok-studio-lite.exe',
]);

function isDefaultAudioDeviceId(rawId) {
  return String(rawId || '').trim().toLowerCase() === DEFAULT_AUDIO_DEVICE_ID;
}

function parsePositivePid(raw) {
  if (raw === null || raw === undefined) return 0;
  if (typeof raw === 'number') {
    return Number.isFinite(raw) && raw > 0 ? Math.floor(raw) : 0;
  }
  const s = String(raw).trim();
  if (!s) return 0;
  const m = /^(\d+)(?:_app_output)?$/i.exec(s);
  if (!m) return 0;
  const n = Number(m[1]);
  return Number.isSafeInteger(n) && n > 0 ? n : 0;
}

function isSelfStudioWindow(item) {
  if (!item || typeof item !== 'object') return true;
  const title = String(item.titleName || '').trim().toLowerCase();
  if (title.includes('tiktok studio lite') || title.includes('tiktok live studio lite')) {
    return true;
  }
  const exeBase = normalizeExeBasename(item.executeName || item.exePath || item.exe);
  return Boolean(
    exeBase &&
      (exeBase === 'tiktok-studio-lite.exe' ||
        exeBase.startsWith('tiktok-studio-lite.') ||
        exeBase === 'mediasdk_server.exe' ||
        exeBase === 'tiktok live studio.exe')
  );
}

const IGNORED_OS_WINDOW_TITLES = new Set([
  'program manager',
  'default ime',
  'msctfime ui',
  'windows input experience',
  'microsoft text input application',
]);

function filterEnumeratedCaptureWindows(items) {
  if (!Array.isArray(items)) return [];
  return items.filter((item) => {
    if (!item || isSelfStudioWindow(item)) return false;
    const title = String(item.titleName || '').trim();
    if (!title) return false;
    if (IGNORED_OS_WINDOW_TITLES.has(title.toLowerCase())) return false;
    return true;
  });
}

function mergeCaptureWindows(primary, secondary) {
  const out = [];
  const seen = new Set();
  const pushList = (list) => {
    for (const item of filterEnumeratedCaptureWindows(list)) {
      const hwnd = String(item.hwnd || '').trim();
      const key =
        hwnd && hwnd !== '0'
          ? `hwnd:${hwnd}`
          : `name:${normalizeExeBasename(item.executeName || item.exe)}|${String(item.titleName || '')
              .trim()
              .toLowerCase()}`;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push(item);
    }
  };
  pushList(primary);
  pushList(secondary);
  return out;
}

function filterEnumeratedAppAudios(devices) {
  if (!Array.isArray(devices)) return [];
  const out = [];
  const seen = new Set();
  for (const item of devices) {
    if (!item || typeof item !== 'object') continue;
    const id = String(item.id || '').trim();
    if (!id || seen.has(id)) continue;
    const exeBase = normalizeExeBasename(item.exe || item.name);
    const nameBase = normalizeExeBasename(item.name);
    if (
      (exeBase && SELF_AUDIO_EXCLUSION_EXES.has(exeBase)) ||
      (nameBase && SELF_AUDIO_EXCLUSION_EXES.has(nameBase))
    ) {
      continue;
    }
    seen.add(id);
    out.push({
      id,
      name: String(item.name || '').trim(),
      exe: String(item.exe || '').trim(),
      deviceTransportType: String(item.deviceTransportType || ''),
    });
  }
  return out;
}

function resolveAudioDeviceForChannel(channel, liveAudio = {}) {
  const ch = channel && typeof channel === 'object' ? channel : {};
  const kind = String(ch.kind || 'mic').trim().toLowerCase();
  const devObj = ch.device && typeof ch.device === 'object' ? ch.device : {};
  const rawId = String(devObj.id || ch.deviceId || '').trim();

  const list =
    kind === 'speaker'
      ? Array.isArray(liveAudio.speakers)
        ? liveAudio.speakers
        : []
      : Array.isArray(liveAudio.microphones)
        ? liveAudio.microphones
        : [];
  const preferredDefault =
    kind === 'speaker' ? liveAudio.defaultOutput || null : liveAudio.defaultInput || null;

  if (isDefaultAudioDeviceId(rawId)) {
    const chosen =
      (preferredDefault && String(preferredDefault.id || '').trim() ? preferredDefault : null) ||
      list.find((d) => d && String(d.id || '').trim()) ||
      null;
    if (!chosen) {
      return { resolved: false, usesDefault: true, device: null, deviceId: '' };
    }
    const resolvedId = String(chosen.id).trim();
    return {
      resolved: true,
      usesDefault: true,
      deviceId: resolvedId,
      device: {
        id: resolvedId,
        name: String(chosen.name || devObj.name || ''),
        deviceTransportType: String(chosen.deviceTransportType || ''),
      },
    };
  }

  if (!rawId) {
    return { resolved: false, usesDefault: false, device: null, deviceId: '' };
  }

  const liveMatch = list.find((d) => d && String(d.id || '').trim() === rawId) || null;
  const resolvedDevice = liveMatch
    ? {
        ...devObj,
        id: rawId,
        name: String(liveMatch.name || devObj.name || ''),
        deviceTransportType: String(
          liveMatch.deviceTransportType || devObj.deviceTransportType || ''
        ),
      }
    : {
        ...devObj,
        id: rawId,
        name: String(devObj.name || ''),
      };

  return {
    resolved: true,
    usesDefault: false,
    deviceId: rawId,
    device: resolvedDevice,
  };
}

function resolveAppAudioTarget(channel, liveContext = {}) {
  const ch = channel && typeof channel === 'object' ? channel : {};
  const target = ch.target && typeof ch.target === 'object' ? ch.target : {};
  const devObj = ch.device && typeof ch.device === 'object' ? ch.device : {};

  const targetPid = parsePositivePid(target.pid) || parsePositivePid(devObj.id);
  const rawExe =
    target.exeName ||
    devObj.exe ||
    (/\.exe$/i.test(String(devObj.name || '').trim()) ? devObj.name : '');
  const targetExe = normalizeExeBasename(rawExe);
  const targetTitle = String(target.windowTitle || '').trim().toLowerCase();
  const fallbackName = String(
    target.exeName || devObj.name || ch.name || (targetPid ? `PID ${targetPid}` : '')
  ).trim();

  const appAudios = Array.isArray(liveContext.appAudios)
    ? liveContext.appAudios.filter((a) => a && parsePositivePid(a.id) > 0)
    : [];
  const allWindows = [
    ...(Array.isArray(liveContext.games) ? liveContext.games : []),
    ...(Array.isArray(liveContext.windows) ? liveContext.windows : []),
  ].filter((w) => w && parsePositivePid(w.pid) > 0);
  const isPidAlive = typeof liveContext.isPidAlive === 'function' ? liveContext.isPidAlive : null;

  const appExeMatches = (entry, wantExe) => {
    if (!wantExe) return true;
    const e1 = normalizeExeBasename(entry.exe);
    const e2 = normalizeExeBasename(entry.name);
    return e1 === wantExe || e2 === wantExe;
  };

  const titleScoreForPid = (pidNum) => {
    if (!targetTitle) return 0;
    let best = 0;
    for (const w of allWindows) {
      if (parsePositivePid(w.pid) !== pidNum) continue;
      const t = String(w.titleName || '').trim().toLowerCase();
      if (!t) continue;
      if (t === targetTitle) return 3;
      if (t.includes(targetTitle) || targetTitle.includes(t)) best = Math.max(best, 2);
    }
    return best;
  };

  const buildResult = (pidNum, name, exe, matchedVia) => {
    const pidStr = String(pidNum);
    const outDev = {
      id: pidStr,
      name: String(name || fallbackName || pidStr),
    };
    if (exe) outDev.exe = String(exe);
    return {
      resolved: true,
      pid: pidStr,
      deviceId: pidStr,
      device: outDev,
      matchedVia,
      reResolved: targetPid > 0 && pidNum !== targetPid,
    };
  };

  // 1. Exact PID in live EnumAppAudio (confirming exe matches when exeName is specified)
  if (targetPid > 0) {
    const exactApp = appAudios.find(
      (a) => parsePositivePid(a.id) === targetPid && appExeMatches(a, targetExe)
    );
    if (exactApp) {
      return buildResult(targetPid, exactApp.name || fallbackName, exactApp.exe || '', 'appAudioPid');
    }
  }

  // 2. Live EnumAppAudio by exeName (handles restarted games with a new PID)
  if (targetExe) {
    const exeApps = appAudios.filter((a) => appExeMatches(a, targetExe));
    if (exeApps.length > 0) {
      let bestApp = exeApps[0];
      if (exeApps.length > 1 && targetTitle) {
        let bestScore = titleScoreForPid(parsePositivePid(bestApp.id));
        for (const cand of exeApps.slice(1)) {
          const sc = titleScoreForPid(parsePositivePid(cand.id));
          if (sc > bestScore) {
            bestScore = sc;
            bestApp = cand;
          }
        }
      }
      return buildResult(
        parsePositivePid(bestApp.id),
        bestApp.name || fallbackName,
        bestApp.exe || '',
        'appAudioExe'
      );
    }
  }

  // 3. Exact PID in live windows/games (for processes that haven't played audio yet)
  if (targetPid > 0) {
    const exactWin = allWindows.find(
      (w) =>
        parsePositivePid(w.pid) === targetPid &&
        (!targetExe || normalizeExeBasename(w.executeName) === targetExe)
    );
    if (exactWin) {
      return buildResult(
        targetPid,
        exactWin.executeName || fallbackName,
        exactWin.executeName || '',
        'windowPid'
      );
    }
  }

  // 4. Live windows/games by exeName (preferring windowTitle match)
  if (targetExe) {
    const exeWins = allWindows.filter((w) => normalizeExeBasename(w.executeName) === targetExe);
    if (exeWins.length > 0) {
      let bestWin = exeWins[0];
      if (targetTitle) {
        const exactTitleWin = exeWins.find(
          (w) => String(w.titleName || '').trim().toLowerCase() === targetTitle
        );
        const partialTitleWin =
          exactTitleWin ||
          exeWins.find((w) => {
            const t = String(w.titleName || '').trim().toLowerCase();
            return t.length >= 3 && (t.includes(targetTitle) || targetTitle.includes(t));
          });
        if (partialTitleWin) bestWin = partialTitleWin;
      }
      return buildResult(
        parsePositivePid(bestWin.pid),
        bestWin.executeName || fallbackName,
        bestWin.executeName || '',
        'windowExe'
      );
    }
  }

  // 5. Live EnumAppAudio by display name when exeName wasn't provided
  const looseName = String(devObj.name || target.windowTitle || '').trim().toLowerCase();
  if (!targetExe && looseName) {
    const byName = appAudios.find((a) => String(a.name || '').trim().toLowerCase() === looseName);
    if (byName) {
      return buildResult(
        parsePositivePid(byName.id),
        byName.name || fallbackName,
        byName.exe || '',
        'appAudioName'
      );
    }
  }

  // 6. Direct PID fallback (e.g. freshly started windowless process playing audio via ProcessLoopback)
  if (targetPid > 0) {
    const alive = isPidAlive ? Boolean(isPidAlive(targetPid)) : true;
    if (alive) {
      return buildResult(targetPid, fallbackName, String(target.exeName || devObj.exe || ''), 'directPid');
    }
  }

  return {
    resolved: false,
    pid: '',
    deviceId: '',
    device: null,
    matchedVia: 'none',
    reResolved: false,
  };
}

function normalizeAudioOptions(ansOption, agcOption) {
  let ans = Number.isFinite(Number(ansOption)) ? Math.round(Number(ansOption)) : 0;
  if (ans === 4) ans = 5; // AUDIO_ANS_OPTION: 0=CLOSE, 1=LOW, 2=MEDIUM, 3=HIGH, 5=AUTO
  if (![0, 1, 2, 3, 5].includes(ans)) ans = 0;

  let agc = Number.isFinite(Number(agcOption)) ? Math.round(Number(agcOption)) : 1;
  if (![0, 1, 2].includes(agc)) agc = 1; // AUDIO_AGC_OPTION: 0=AUTO, 1=CLOSE, 2=OPEN

  return { ansOption: ans, agcOption: agc };
}

const DESKTOP_WGC_EXE_SET = new Set([
  'msedgewebview2.exe',
  'msedge.exe',
  'chrome.exe',
  'firefox.exe',
  'brave.exe',
  'opera.exe',
  'vivaldi.exe',
  'arc.exe',
  'iexplore.exe',
  'antigravity.exe',
  'code.exe',
  'code - insiders.exe',
  'cursor.exe',
  'windsurf.exe',
  'zed.exe',
  'devenv.exe',
  'electron.exe',
  'discord.exe',
  'discordptb.exe',
  'discordcanary.exe',
  'slack.exe',
  'teams.exe',
  'ms-teams.exe',
  'whatsapp.exe',
  'telegram.exe',
  'zoom.exe',
  'skype.exe',
  'spotify.exe',
  'obs64.exe',
  'obs32.exe',
  'tiktok live studio.exe',
  'tiktok-studio-lite.exe',
  'applicationframehost.exe',
  'explorer.exe',
  'notepad.exe',
  'windowsterminal.exe',
  'powershell.exe',
  'pwsh.exe',
  'cmd.exe',
  'taskmgr.exe',
  'systemsettings.exe',
]);

const DESKTOP_WGC_CLASS_SET = new Set([
  'Chrome_WidgetWin_0',
  'Chrome_WidgetWin_1',
  'Chrome_RenderWidgetHostHWND',
  'CabinetWClass',
  'CASCADIA_HOSTING_WINDOW_CLASS',
  'MozillaWindowClass',
]);

// UWP window classes: only force WGC when hosted by ApplicationFrameHost.exe (or desktop shell/unknown exe),
// NOT when executeName identifies a real UWP game such as Minecraft.Windows.exe (game_visual_source.dll
// explicitly unwraps ApplicationFrameWindow to hook UWP DX11/DX12 swapchains, with 3s fallback to WGC).
const UWP_HOST_CLASS_SET = new Set(['ApplicationFrameWindow', 'Windows.UI.Core.CoreWindow']);

function normalizeExeBasename(rawExe) {
  const s = String(rawExe || '').trim();
  if (!s) return '';
  return s.split(/[\\/]/).pop().trim().toLowerCase();
}

function normalizeHwndKey(rawHwnd) {
  if (rawHwnd === null || rawHwnd === undefined) return '';
  const s = String(rawHwnd).trim();
  if (!s || s === '0' || s === 'null' || s === 'undefined') return '';
  return s;
}

function shouldCaptureGameViaWindowWgc(layer) {
  if (!layer || typeof layer !== 'object') return false;
  if (Boolean(layer.forbidGameInject)) return true;

  const payload = layer.payload && typeof layer.payload === 'object' ? layer.payload : {};
  const exeBase = normalizeExeBasename(layer.executeName || payload.executeName);
  if (exeBase && DESKTOP_WGC_EXE_SET.has(exeBase)) {
    return true;
  }

  const cls = String(layer.className || payload.className || '').trim();
  if (cls && (DESKTOP_WGC_CLASS_SET.has(cls) || /^Chrome_WidgetWin_\d+$/i.test(cls))) {
    return true;
  }

  if (cls && UWP_HOST_CLASS_SET.has(cls) && (!exeBase || exeBase === 'applicationframehost.exe')) {
    return true;
  }

  return false;
}

// Provenance: MediaSDK_Server.exe 1.41.2 0x140253e50 / 0x140253f70 (SourceMgr::ApplyGameWindowClientClip)
// Computes pixel insets from DWMWA_EXTENDED_FRAME_BOUNDS (or GetWindowRect) to the client area.
function computeWindowClientCrop(frameRect, clientScreenRect, isRtl = false) {
  const invalid = {
    valid: false,
    frameWidth: 0,
    frameHeight: 0,
    clientWidth: 0,
    clientHeight: 0,
    insetLeft: 0,
    insetTop: 0,
    insetRight: 0,
    insetBottom: 0,
  };
  if (!frameRect || !clientScreenRect) return invalid;

  const fL = Number(frameRect.left);
  const fT = Number(frameRect.top);
  const fR = Number(frameRect.right);
  const fB = Number(frameRect.bottom);
  const cL = Number(clientScreenRect.left);
  const cT = Number(clientScreenRect.top);
  const cR = Number(clientScreenRect.right);
  const cB = Number(clientScreenRect.bottom);
  if (![fL, fT, fR, fB, cL, cT, cR, cB].every(Number.isFinite)) {
    return invalid;
  }

  const frameWidth = Math.round(fR - fL);
  const frameHeight = Math.round(fB - fT);
  if (frameWidth <= 0 || frameHeight <= 0) return invalid;

  const rawLeft = Math.max(0, Math.round(cL - fL));
  const rawTop = Math.max(0, Math.round(cT - fT));
  const rawRight = Math.max(0, Math.round(fR - cR));
  const rawBottom = Math.max(0, Math.round(fB - cB));

  const insetLeft = isRtl ? rawRight : rawLeft;
  const insetRight = isRtl ? rawLeft : rawRight;
  const insetTop = rawTop;
  const insetBottom = rawBottom;

  if (insetLeft + insetRight >= frameWidth || insetTop + insetBottom >= frameHeight) {
    return invalid;
  }

  return {
    valid: true,
    frameWidth,
    frameHeight,
    clientWidth: frameWidth - insetLeft - insetRight,
    clientHeight: frameHeight - insetTop - insetBottom,
    insetLeft,
    insetTop,
    insetRight,
    insetBottom,
  };
}

function selectWindowClientCropForCapturedSize(dwmCrop, winCrop, capturedW = 0, capturedH = 0) {
  const validDwm = dwmCrop && dwmCrop.valid ? dwmCrop : null;
  const validWin = winCrop && winCrop.valid ? winCrop : null;
  const base = validDwm || validWin;
  if (!base) return null;

  const capW = Math.round(Number(capturedW) || 0);
  const capH = Math.round(Number(capturedH) || 0);
  if (capW <= 0 || capH <= 0) {
    return base;
  }

  // If the capture backend already delivered a client-only texture (no titlebar/borders),
  // avoid double-cropping real content.
  const hasVisibleFrame =
    base.insetLeft > 4 || base.insetTop > 4 || base.insetRight > 4 || base.insetBottom > 4;
  if (
    hasVisibleFrame &&
    Math.abs(capW - base.clientWidth) <= 2 &&
    Math.abs(capH - base.clientHeight) <= 2
  ) {
    return {
      valid: true,
      frameWidth: capW,
      frameHeight: capH,
      clientWidth: capW,
      clientHeight: capH,
      insetLeft: 0,
      insetTop: 0,
      insetRight: 0,
      insetBottom: 0,
    };
  }

  if (validDwm && validWin) {
    const dwmDist = Math.abs(validDwm.frameWidth - capW) + Math.abs(validDwm.frameHeight - capH);
    const winDist = Math.abs(validWin.frameWidth - capW) + Math.abs(validWin.frameHeight - capH);
    return winDist < dwmDist ? validWin : validDwm;
  }
  return base;
}

function normalizeClientCropFromVisualAttr(visualUniAttr, fallbackSize = null) {
  const invalid = {
    valid: false,
    frameWidth: 0,
    frameHeight: 0,
    clientWidth: 0,
    clientHeight: 0,
    insetLeft: 0,
    insetTop: 0,
    insetRight: 0,
    insetBottom: 0,
  };
  const attr = visualUniAttr && typeof visualUniAttr === 'object' ? visualUniAttr : null;
  const sizeObj =
    (attr && attr.size && Number(attr.size.x) > 0 && Number(attr.size.y) > 0 && attr.size) ||
    (attr &&
      attr.transform &&
      attr.transform.size &&
      Number(attr.transform.size.x) > 0 &&
      Number(attr.transform.size.y) > 0 &&
      attr.transform.size) ||
    fallbackSize;
  const frameWidth = Math.round(Number(sizeObj && sizeObj.x) || 0);
  const frameHeight = Math.round(Number(sizeObj && sizeObj.y) || 0);
  if (frameWidth <= 0 || frameHeight <= 0) return invalid;

  const prep = (attr && attr.prepareClip) || {};
  const clip = (attr && attr.transform && attr.transform.clip) || {};

  const insetLeft = Math.max(
    0,
    Math.round((Number(prep.x) || 0) * frameWidth + (Number(clip.x) || 0))
  );
  const insetTop = Math.max(
    0,
    Math.round((Number(prep.y) || 0) * frameHeight + (Number(clip.y) || 0))
  );
  const insetRight = Math.max(
    0,
    Math.round((Number(prep.z) || 0) * frameWidth + (Number(clip.z) || 0))
  );
  const insetBottom = Math.max(
    0,
    Math.round((Number(prep.w) || 0) * frameHeight + (Number(clip.w) || 0))
  );

  if (insetLeft + insetRight >= frameWidth || insetTop + insetBottom >= frameHeight) {
    return invalid;
  }

  return {
    valid: true,
    frameWidth,
    frameHeight,
    clientWidth: frameWidth - insetLeft - insetRight,
    clientHeight: frameHeight - insetTop - insetBottom,
    insetLeft,
    insetTop,
    insetRight,
    insetBottom,
  };
}

// Provenance: MediaSDK_Server.exe 1.41.2 VISUAL_CAPTURE_TYPE enum (mediasdk_proto.json)
const WINDOW_CAPTURE_TYPES = new Set([2, 3]); // CAPTURE_TYPE_WGC, CAPTURE_TYPE_BITBLT
const GAME_INJECT_CAPTURE_TYPES = new Set([4, 5]); // CAPTURE_TYPE_GAME_INJECT_TEXTURE, CAPTURE_TYPE_GAME_INJECT_MEMORY

function isValidDimensionPair(sizeObj) {
  return Boolean(
    sizeObj &&
      Number.isFinite(Number(sizeObj.x)) &&
      Number.isFinite(Number(sizeObj.y)) &&
      Number(sizeObj.x) >= 16 &&
      Number(sizeObj.y) >= 16
  );
}

function buildClientCropFrameKey(hwnd, capturedSize, windowSize) {
  const hwndStr = String(hwnd || '');
  const capW = isValidDimensionPair(capturedSize) ? Math.round(Number(capturedSize.x)) : 0;
  const capH = isValidDimensionPair(capturedSize) ? Math.round(Number(capturedSize.y)) : 0;
  const winW = isValidDimensionPair(windowSize) ? Math.round(Number(windowSize.x)) : 0;
  const winH = isValidDimensionPair(windowSize) ? Math.round(Number(windowSize.y)) : 0;
  return `${hwndStr}:${capW}x${capH}:${winW}x${winH}`;
}

// Resolves clean raw window client insets and source dimensions without ever feeding our own
// post-SetVisualUniAttr composed transform.clip (insets + user Fill/custom crop) back into clientCrop.
function resolveVisualClientCropState({
  backend = '',
  customUniAttrApplied = false,
  isVisualReady = false,
  visualAttr = null,
  eventReadySize = null,
  eventTransformSize = null,
  windowSize = null,
  previousClientCrop = null,
  previousFrameKey = '',
  hwnd = '',
  win32Crop = null,
  win32Queried = false,
  captureType = null,
  fallbackSourceWidth = 0,
  fallbackSourceHeight = 0,
} = {}) {
  const isClientWindowBackend = backend === 'ls_game_client_wgc' || backend === 'ls_window';
  const isGameHook = backend === 'ls_game';
  if (!isClientWindowBackend && !isGameHook) {
    return {
      clientCrop: previousClientCrop || null,
      frameKey: previousFrameKey || '',
      sourceWidth: Math.round(Number(fallbackSourceWidth) || 0),
      sourceHeight: Math.round(Number(fallbackSourceHeight) || 0),
      needsWin32Query: false,
      capturedWidth: 0,
      capturedHeight: 0,
    };
  }

  // GetVisualUniAttr and OnVisualTransformChangedEvent echo our own SetVisualUniAttr size before
  // any real frame arrives, so only trust them once the visual is actually ready.
  // Once ready, prefer the live GetVisualUniAttr / OnVisualTransformChangedEvent dimensions over
  // the initial OnVisualReadyEvent size so dynamic game/window resizes (e.g. 854x480 -> 1920x1009)
  // immediately supersede stale startup dimensions.
  const realCapturedSize =
    (isVisualReady && visualAttr && isValidDimensionPair(visualAttr.size) && visualAttr.size) ||
    (isVisualReady && isValidDimensionPair(eventTransformSize) && eventTransformSize) ||
    (isValidDimensionPair(eventReadySize) && eventReadySize) ||
    null;

  const capW = realCapturedSize ? Math.round(Number(realCapturedSize.x)) : 0;
  const capH = realCapturedSize ? Math.round(Number(realCapturedSize.y)) : 0;
  const frameKey = buildClientCropFrameKey(hwnd, realCapturedSize, windowSize);
  const validPrevCrop = previousClientCrop && previousClientCrop.valid ? previousClientCrop : null;
  const validWin32Crop = win32Crop && win32Crop.valid ? win32Crop : null;

  // Once SetVisualUniAttr has been applied, visualAttr.transform.clip holds OUR composed clip
  // (window insets + user Fill/custom crop) and must never be re-parsed as raw window insets.
  let attrCrop = null;
  let attrHasInsets = false;
  if (!customUniAttrApplied) {
    const fallbackSize = realCapturedSize || windowSize || null;
    const parsed = normalizeClientCropFromVisualAttr(visualAttr, fallbackSize);
    if (parsed.valid) {
      attrCrop = parsed;
      attrHasInsets =
        parsed.insetLeft > 0 ||
        parsed.insetTop > 0 ||
        parsed.insetRight > 0 ||
        parsed.insetBottom > 0;
    }
  }

  const capTypeNum =
    captureType === null || captureType === undefined ? null : Number(captureType);
  const gameHookFellBackToWindow = isGameHook && WINDOW_CAPTURE_TYPES.has(capTypeNum);
  const gameHookConfirmedInject = isGameHook && GAME_INJECT_CAPTURE_TYPES.has(capTypeNum);

  if (isClientWindowBackend || gameHookFellBackToWindow) {
    let chosenCrop = null;
    if (!customUniAttrApplied && attrHasInsets) {
      chosenCrop = attrCrop;
    } else if (validWin32Crop) {
      chosenCrop = validWin32Crop;
    } else if (validPrevCrop && previousFrameKey && previousFrameKey === frameKey) {
      chosenCrop = validPrevCrop;
    } else if (hwnd && !win32Queried) {
      return {
        clientCrop: validPrevCrop,
        frameKey,
        sourceWidth: validPrevCrop
          ? validPrevCrop.clientWidth
          : Math.round(Number(fallbackSourceWidth) || 0),
        sourceHeight: validPrevCrop
          ? validPrevCrop.clientHeight
          : Math.round(Number(fallbackSourceHeight) || 0),
        needsWin32Query: true,
        capturedWidth: capW,
        capturedHeight: capH,
      };
    } else if (validPrevCrop) {
      chosenCrop = validPrevCrop;
    } else if (!customUniAttrApplied && attrCrop) {
      chosenCrop = attrCrop;
    }

    if (chosenCrop && chosenCrop.valid) {
      return {
        clientCrop: chosenCrop,
        frameKey,
        sourceWidth: chosenCrop.clientWidth,
        sourceHeight: chosenCrop.clientHeight,
        needsWin32Query: false,
        capturedWidth: capW,
        capturedHeight: capH,
      };
    }

    const fallbackW =
      capW ||
      (isValidDimensionPair(windowSize) ? Math.round(Number(windowSize.x)) : 0) ||
      Math.round(Number(fallbackSourceWidth) || 0);
    const fallbackH =
      capH ||
      (isValidDimensionPair(windowSize) ? Math.round(Number(windowSize.y)) : 0) ||
      Math.round(Number(fallbackSourceHeight) || 0);
    return {
      clientCrop: null,
      frameKey,
      sourceWidth: fallbackW,
      sourceHeight: fallbackH,
      needsWin32Query: false,
      capturedWidth: capW,
      capturedHeight: capH,
    };
  }

  // ls_game hook path
  if (!customUniAttrApplied && attrHasInsets && !gameHookConfirmedInject) {
    return {
      clientCrop: attrCrop,
      frameKey,
      sourceWidth: attrCrop.clientWidth,
      sourceHeight: attrCrop.clientHeight,
      needsWin32Query: false,
      capturedWidth: capW,
      capturedHeight: capH,
    };
  }

  if (validPrevCrop && !gameHookConfirmedInject) {
    if (previousFrameKey && previousFrameKey === frameKey) {
      return {
        clientCrop: validPrevCrop,
        frameKey,
        sourceWidth: validPrevCrop.clientWidth,
        sourceHeight: validPrevCrop.clientHeight,
        needsWin32Query: false,
        capturedWidth: capW,
        capturedHeight: capH,
      };
    }
    if (validWin32Crop) {
      return {
        clientCrop: validWin32Crop,
        frameKey,
        sourceWidth: validWin32Crop.clientWidth,
        sourceHeight: validWin32Crop.clientHeight,
        needsWin32Query: false,
        capturedWidth: capW,
        capturedHeight: capH,
      };
    }
    if (hwnd && !win32Queried) {
      return {
        clientCrop: validPrevCrop,
        frameKey,
        sourceWidth: validPrevCrop.clientWidth,
        sourceHeight: validPrevCrop.clientHeight,
        needsWin32Query: true,
        capturedWidth: capW,
        capturedHeight: capH,
      };
    }
    return {
      clientCrop: validPrevCrop,
      frameKey,
      sourceWidth: validPrevCrop.clientWidth,
      sourceHeight: validPrevCrop.clientHeight,
      needsWin32Query: false,
      capturedWidth: capW,
      capturedHeight: capH,
    };
  }

  // Hooked swapchain backbuffer is already client-area only (never treat our Fill/user crop as insets)
  const hookW =
    capW ||
    (isValidDimensionPair(windowSize) ? Math.round(Number(windowSize.x)) : 0) ||
    Math.round(Number(fallbackSourceWidth) || 0);
  const hookH =
    capH ||
    (isValidDimensionPair(windowSize) ? Math.round(Number(windowSize.y)) : 0) ||
    Math.round(Number(fallbackSourceHeight) || 0);
  return {
    clientCrop: null,
    frameKey,
    sourceWidth: hookW,
    sourceHeight: hookH,
    needsWin32Query: false,
    capturedWidth: capW,
    capturedHeight: capH,
  };
}

// Provenance: MediaSDK_Server.exe 1.41.2 SourceMgr::CreateGameSource (forbidGameInject=true) +
// SourceMgr::ApplyGameWindowClientClip. Passing forbidGameInject=true creates a WGC window source
// (implVersion=2) wrapped as a game source so MediaSDK_Server natively clips window borders/titlebar.
function buildClientAreaWindowCreateParams(rawWindowParam, options = {}) {
  const forceWinrt = options.forceWinrt !== false;
  const sanitized = sanitizeWindowParam(rawWindowParam);
  sanitized.showCursor = options.showCursor !== false;
  sanitized.compatiable = !forceWinrt;
  const fps = Math.max(1, Number(options.fps) || 60);

  return {
    forceWinrt,
    windowParam: sanitized,
    gameClientWindowParam: {
      gameParam: sanitized,
      limitFps: fps,
      implVersion: 2,
      enableCpu: false,
      enableLimit: true,
      errorReportTime: 5,
      forbidGameInject: true,
    },
    windowFallbackParam: {
      windowParam: sanitized,
      forceWinrt,
      implVersion: forceWinrt ? 2 : 1,
    },
  };
}

function resolveLayerWithLiveSourceSize(layer, entry = null) {
  const safeLayer = layer && typeof layer === 'object' ? { ...layer } : {};
  if (!entry || typeof entry !== 'object') {
    return safeLayer;
  }
  const backend = String(entry.backend || '');
  const isLiveCaptureBackend =
    backend === 'ls_game' ||
    backend === 'ls_game_client_wgc' ||
    backend === 'ls_window' ||
    backend === 'ls_monitor' ||
    backend === 'ls_camera';
  if (!isLiveCaptureBackend) {
    return safeLayer;
  }
  const liveW = Number(entry.sourceWidth) || 0;
  const liveH = Number(entry.sourceHeight) || 0;
  if (Number.isFinite(liveW) && liveW >= 16 && Number.isFinite(liveH) && liveH >= 16) {
    safeLayer.sourceWidth = liveW;
    safeLayer.sourceHeight = liveH;
  }
  return safeLayer;
}

function shouldResyncDynamicVisual({
  liveWidth = 0,
  liveHeight = 0,
  appliedRawWidth = 0,
  appliedRawHeight = 0,
  captureType = null,
  appliedCaptureType = null,
} = {}) {
  const capChanged =
    captureType !== null &&
    captureType !== undefined &&
    Number.isFinite(Number(captureType)) &&
    (appliedCaptureType === null ||
      appliedCaptureType === undefined ||
      Number(captureType) !== Number(appliedCaptureType));
  if (capChanged) {
    return true;
  }
  const lw = Number(liveWidth) || 0;
  const lh = Number(liveHeight) || 0;
  if (!Number.isFinite(lw) || !Number.isFinite(lh) || lw < 16 || lh < 16) {
    return false;
  }
  const aw = Number(appliedRawWidth) || 0;
  const ah = Number(appliedRawHeight) || 0;
  if (!Number.isFinite(aw) || !Number.isFinite(ah) || aw < 16 || ah < 16) {
    return true;
  }
  return Math.abs(lw - aw) >= 2 || Math.abs(lh - ah) >= 2;
}

function composeLayerTransformWithClientCrop(
  layer,
  canvasW,
  canvasH,
  fps,
  visualType,
  clientCrop = null
) {
  const safeLayer = layer && typeof layer === 'object' ? layer : {};
  const hasClientCrop = Boolean(
    clientCrop &&
      clientCrop.valid &&
      Number(clientCrop.frameWidth) > 0 &&
      Number(clientCrop.frameHeight) > 0 &&
      Number(clientCrop.clientWidth) > 0 &&
      Number(clientCrop.clientHeight) > 0
  );

  const rawW = hasClientCrop
    ? Number(clientCrop.frameWidth)
    : Math.max(1, Number(safeLayer.sourceWidth) || canvasW);
  const rawH = hasClientCrop
    ? Number(clientCrop.frameHeight)
    : Math.max(1, Number(safeLayer.sourceHeight) || canvasH);

  const insetL = hasClientCrop ? Math.max(0, Number(clientCrop.insetLeft) || 0) : 0;
  const insetT = hasClientCrop ? Math.max(0, Number(clientCrop.insetTop) || 0) : 0;
  const insetR = hasClientCrop ? Math.max(0, Number(clientCrop.insetRight) || 0) : 0;
  const insetB = hasClientCrop ? Math.max(0, Number(clientCrop.insetBottom) || 0) : 0;

  const clientW = Math.max(1, rawW - insetL - insetR);
  const clientH = Math.max(1, rawH - insetT - insetB);

  const userCropL = Math.max(0, Number(safeLayer.cropLeft) || 0);
  const userCropT = Math.max(0, Number(safeLayer.cropTop) || 0);
  const userCropR = Math.max(0, Number(safeLayer.cropRight) || 0);
  const userCropB = Math.max(0, Number(safeLayer.cropBottom) || 0);

  const maxUserH = Math.max(0, clientW - 1);
  const maxUserV = Math.max(0, clientH - 1);
  const clampedL = Math.min(userCropL, maxUserH);
  const clampedR = Math.min(userCropR, Math.max(0, maxUserH - clampedL));
  const clampedT = Math.min(userCropT, maxUserV);
  const clampedB = Math.min(userCropB, Math.max(0, maxUserV - clampedT));

  const totalClipL = insetL + clampedL;
  const totalClipT = insetT + clampedT;
  const totalClipR = insetR + clampedR;
  const totalClipB = insetB + clampedB;

  const clippedW = Math.max(1, rawW - totalClipL - totalClipR);
  const clippedH = Math.max(1, rawH - totalClipT - totalClipB);

  const dispW = Math.max(4, Number(safeLayer.width) || canvasW);
  const dispH = Math.max(4, Number(safeLayer.height) || canvasH);
  const scaleX = dispW / clippedW;
  const scaleY = dispH / clippedH;
  const x = Number.isFinite(Number(safeLayer.x)) ? Number(safeLayer.x) : 0;
  const y = Number.isFinite(Number(safeLayer.y)) ? Number(safeLayer.y) : 0;

  return {
    type: Number(visualType) || 3,
    layout: 0, // LAYOUT_NONE
    canvasSize: { x: canvasW, y: canvasH },
    size: { x: rawW, y: rawH },
    fps,
    visible: safeLayer.visible !== false,
    locked: Boolean(safeLayer.locked),
    unlimitedMove: true,
    transform: {
      size: { x: rawW, y: rawH },
      scale: { x: scaleX, y: scaleY },
      translate: { x, y },
      clip: { x: totalClipL, y: totalClipT, z: totalClipR, w: totalClipB },
      flipH: Boolean(safeLayer.flipH),
      flipV: Boolean(safeLayer.flipV),
      angle: Number(safeLayer.angle) || 0,
    },
  };
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/async/30186.09d686bd.js module 763030 (nv):
// GET /webcast/room/hashtag/list/ -> data.game_tag_list (each item has id, show_name, full_name, short_name).
function parseGameTagsResponse(rawResponse) {
  const root = rawResponse && typeof rawResponse === 'object' ? rawResponse : {};
  const data = root.data && typeof root.data === 'object' ? root.data : root;

  let rawList = [];
  if (Array.isArray(data.game_tag_list)) {
    rawList = data.game_tag_list;
  } else if (Array.isArray(data.game_tags)) {
    rawList = data.game_tags;
  } else if (Array.isArray(data.tags)) {
    rawList = data.tags;
  } else {
    const topics =
      (Array.isArray(data.live_studio_hashtag) && data.live_studio_hashtag) ||
      (Array.isArray(data.third_party_hashtag) && data.third_party_hashtag) ||
      (Array.isArray(data.hashtag) && data.hashtag) ||
      [];
    const gamingTopic = topics.find(
      (t) => t && (Number(t.id) === 5 || Number(t.first_topic && t.first_topic.id) === 5)
    );
    if (gamingTopic && Array.isArray(gamingTopic.second_topic)) {
      rawList = gamingTopic.second_topic;
    }
  }

  const tags = [];
  const seen = new Set();
  for (const item of rawList) {
    if (!item || typeof item !== 'object') continue;
    const rawId = item.id !== undefined && item.id !== null ? String(item.id).trim() : '';
    if (!rawId || rawId === '0') continue;
    const name = String(
      item.show_name || item.full_name || item.short_name || item.name || item.title || ''
    ).trim();
    if (!name) continue;
    if (seen.has(rawId)) continue;
    seen.add(rawId);
    tags.push({ id: rawId, name });
  }

  return { tags };
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/async/30186.09d686bd.js getCreateRoomParams (H)
// Gaming hashtag id = 5; fallback game_tag_id = -1 ("Other Game") when Gaming is selected without a specific tag.
function buildCreateRoomTopicParams(params = {}, createInfo = null) {
  const p = params && typeof params === 'object' ? params : {};
  const ci = createInfo && typeof createInfo === 'object' ? createInfo : null;

  const explicitHashtag =
    p.hashtagId !== undefined && p.hashtagId !== null && String(p.hashtagId).trim() !== ''
      ? String(p.hashtagId).trim()
      : '';
  const explicitGameTag =
    p.gameTagId !== undefined && p.gameTagId !== null && String(p.gameTagId).trim() !== ''
      ? String(p.gameTagId).trim()
      : '';

  let hashtagId;
  if (explicitHashtag) {
    hashtagId = explicitHashtag;
  } else if (p.isGameTopic === false) {
    hashtagId = '0';
  } else if (explicitGameTag && explicitGameTag !== '0') {
    hashtagId = '5';
  } else if (p.isGameTopic === true) {
    hashtagId = '5';
  } else if (ci && ci.hashtag && ci.hashtag.id) {
    hashtagId = String(ci.hashtag.id);
  } else {
    hashtagId = '5';
  }

  let gameTagId = '0';
  if (hashtagId !== '5' && p.isGameTopic === false) {
    gameTagId = '0';
  } else if (explicitGameTag) {
    gameTagId = explicitGameTag;
  } else if (hashtagId === '5') {
    if (ci && ci.game_tag && ci.game_tag.id && String(ci.game_tag.id) !== '0') {
      gameTagId = String(ci.game_tag.id);
    } else if (
      ci &&
      ci.hashtag &&
      ci.hashtag.game_tag &&
      ci.hashtag.game_tag.id &&
      String(ci.hashtag.game_tag.id) !== '0'
    ) {
      gameTagId = String(ci.hashtag.game_tag.id);
    } else {
      gameTagId = '-1';
    }
  }

  return { hashtagId, gameTagId };
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/modal.00e4f184.js (M={1:1,4:1,2:2,3:3,5:4,6:5})
const BOOST_CARD_GOAL_TIER_LEVEL = Object.freeze({
  1: 1,
  4: 1,
  2: 2,
  3: 3,
  5: 4,
  6: 5,
});

// Provenance: TikTok LIVE Studio 1.41.2 static/js/modal.00e4f184.js consume error status codes
const BOOST_CARD_CONSUME_ERROR_MESSAGES = Object.freeze({
  4003078: "You can't use boost cards right now. Try again later.",
  4003079: 'You can only use one boost card per LIVE.',
  4003080: 'Too many creators are using boost cards right now. Try again later.',
});

function pickNonEmptyString(...values) {
  for (const val of values) {
    if (val === undefined || val === null) continue;
    const s = String(val).trim();
    if (s.length > 0) return s;
  }
  return '';
}

function parseWebcastStatusCode(rawResponse) {
  if (!rawResponse || typeof rawResponse !== 'object') return -1;
  const raw = rawResponse.status_code;
  if (raw === undefined || raw === null || raw === '') return -1;
  const n = Number(raw);
  return Number.isFinite(n) ? Math.trunc(n) : -1;
}

function parseNonNegInt(raw) {
  if (raw === undefined || raw === null || raw === '') return 0;
  const n = Number(raw);
  return Number.isFinite(n) && n > 0 ? Math.trunc(n) : 0;
}

function normalizeUnixSeconds(raw) {
  const n = parseNonNegInt(raw);
  return n > 1e12 ? Math.floor(n / 1000) : n;
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/modal.00e4f184.js & static/js/28455.ec179f97.js:
// GET /webcast/boost/card/list/?ver=2
function buildBoostCardListQuery() {
  const qs = new URLSearchParams();
  qs.set('ver', '2');
  return qs.toString();
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/async/8504.a255e9e0.js updateBoostCards()
// and static/js/modal.00e4f184.js BoostCardUsePanel.
function normalizeBoostCardListResponse(rawResponse) {
  const root = rawResponse && typeof rawResponse === 'object' ? rawResponse : {};
  const data = root.data && typeof root.data === 'object' ? root.data : {};
  const statusCode = parseWebcastStatusCode(root);
  const ok = statusCode === 0;

  if (!ok) {
    const message =
      pickNonEmptyString(data.prompts, data.message, root.prompts, root.message) ||
      `Boost card list failed (status_code=${statusCode})`;
    return {
      ok: false,
      statusCode,
      message,
      cards: [],
      total: 0,
    };
  }

  let rawList = [];
  if (Array.isArray(data.cards)) {
    rawList = data.cards;
  } else if (Array.isArray(data.boost_cards)) {
    rawList = data.boost_cards;
  } else if (Array.isArray(data.card_list)) {
    rawList = data.card_list;
  }

  const cards = [];
  const seen = new Set();
  for (const item of rawList) {
    if (!item || typeof item !== 'object') continue;
    const id = pickNonEmptyString(item.id_str, item.id, item.card_id_str, item.card_id);
    if (!id || id === '0' || seen.has(id)) continue;
    seen.add(id);

    const taskId = pickNonEmptyString(item.task_id, item.taskId);
    const goalTier = parseNonNegInt(
      item.goal_tier !== undefined ? item.goal_tier : item.goalTier
    );
    const rawTier = parseNonNegInt(item.tier);
    const displayLevel =
      BOOST_CARD_GOAL_TIER_LEVEL[goalTier] || (goalTier > 0 ? goalTier : rawTier);

    const name =
      pickNonEmptyString(item.name, item.card_name, item.title) ||
      (displayLevel > 0 ? `Tier ${displayLevel} Boost Card` : 'Boost Card');

    let status = 0;
    const rawStatus =
      item.status !== undefined && item.status !== null && item.status !== ''
        ? item.status
        : item.card_status;
    if (rawStatus !== undefined && rawStatus !== null && rawStatus !== '') {
      const parsedStatus = Number(rawStatus);
      if (Number.isFinite(parsedStatus)) {
        status = Math.trunc(parsedStatus);
      }
    }

    const expireTime = normalizeUnixSeconds(
      item.expire_time !== undefined ? item.expire_time : item.expireTime
    );
    const effectiveDurationSec = parseNonNegInt(
      item.effective_duration !== undefined
        ? item.effective_duration
        : item.effectiveDuration !== undefined
          ? item.effectiveDuration
          : item.effective_duration_sec !== undefined
            ? item.effective_duration_sec
            : item.effectiveDurationSec
    );
    const cardSource = pickNonEmptyString(
      item.card_source,
      item.cardSource,
      item.task_source,
      item.taskSource
    );

    cards.push({
      id,
      taskId,
      name,
      status,
      expireTime,
      effectiveDurationSec,
      cardSource,
    });
  }

  return {
    ok: true,
    statusCode: 0,
    message: '',
    cards,
    total: cards.length,
  };
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/modal.00e4f184.js:
// POST /webcast/boost/card/consume/ (x-www-form-urlencoded: card_id, room_id)
function buildConsumeBoostCardPayload(params = {}) {
  const p = params && typeof params === 'object' ? params : {};
  const roomId = pickNonEmptyString(p.roomId, p.room_id);
  const cardId = pickNonEmptyString(p.cardId, p.card_id);
  const taskId = pickNonEmptyString(p.taskId, p.task_id);

  if (!roomId || roomId === '0' || !cardId || cardId === '0') {
    return {
      ok: false,
      error: 'Missing required roomId or cardId',
      roomId: roomId === '0' ? '' : roomId,
      cardId: cardId === '0' ? '' : cardId,
      taskId,
      body: '',
    };
  }

  const form = new URLSearchParams();
  form.set('card_id', cardId);
  form.set('room_id', roomId);

  return {
    ok: true,
    error: '',
    roomId,
    cardId,
    taskId,
    body: form.toString(),
  };
}

function normalizeConsumeBoostCardResponse(rawResponse, fallbackTaskId = '') {
  const root = rawResponse && typeof rawResponse === 'object' ? rawResponse : {};
  const data = root.data && typeof root.data === 'object' ? root.data : {};
  const statusCode = parseWebcastStatusCode(root);
  const ok = statusCode === 0;
  const taskId = pickNonEmptyString(data.task_id, data.taskId, fallbackTaskId);

  if (!ok) {
    const message =
      pickNonEmptyString(data.prompts, data.message, root.prompts, root.message) ||
      BOOST_CARD_CONSUME_ERROR_MESSAGES[statusCode] ||
      `Consume boost card failed (status_code=${statusCode})`;
    return {
      ok: false,
      statusCode,
      message,
      taskId,
      endTime: 0,
    };
  }

  const endTime = normalizeUnixSeconds(
    data.boost_end_time !== undefined
      ? data.boost_end_time
      : data.end_time !== undefined
        ? data.end_time
        : data.endTime
  );

  return {
    ok: true,
    statusCode: 0,
    message: '',
    taskId,
    endTime,
  };
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/28455.ec179f97.js (module 615041),
// static/js/liveChatFloat.32bc024a.js (module 615041), and static/js/modal.00e4f184.js:
// POST /webcast/boost/card/ack/ (x-www-form-urlencoded: room_id, ack_type where 1=new tip, 2=panel list)
function buildAckBoostCardPayload(params = {}) {
  const p = params && typeof params === 'object' ? params : {};
  const roomId = pickNonEmptyString(p.roomId, p.room_id);
  if (!roomId || roomId === '0') {
    return {
      ok: false,
      error: 'Missing required roomId',
      roomId: '',
      ackType: 2,
      body: '',
    };
  }

  const rawAckType = p.ackType !== undefined ? p.ackType : p.ack_type;
  const ackType = Number(rawAckType) === 1 ? 1 : 2;
  const form = new URLSearchParams();
  form.set('room_id', roomId);
  form.set('ack_type', String(ackType));

  return {
    ok: true,
    error: '',
    roomId,
    ackType,
    body: form.toString(),
  };
}

function normalizeAckBoostCardResponse(rawResponse) {
  const statusCode = parseWebcastStatusCode(rawResponse);
  return {
    ok: statusCode === 0,
    statusCode,
  };
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/28455.ec179f97.js (module 852927):
// GET /webcast/boost/card/boosted_users/?room_id=<roomId>&need_points=true
function buildBoostedUsersQuery(params = {}) {
  const p = params && typeof params === 'object' ? params : {};
  const roomId = pickNonEmptyString(p.roomId, p.room_id);
  if (!roomId || roomId === '0') {
    return {
      ok: false,
      error: 'Missing required roomId',
      roomId: '',
      query: '',
    };
  }

  const qs = new URLSearchParams();
  qs.set('room_id', roomId);
  qs.set('need_points', 'true');

  return {
    ok: true,
    error: '',
    roomId,
    query: qs.toString(),
  };
}

function normalizeBoostedUsersResponse(rawResponse) {
  const root = rawResponse && typeof rawResponse === 'object' ? rawResponse : {};
  const data = root.data && typeof root.data === 'object' ? root.data : {};
  const statusCode = parseWebcastStatusCode(root);
  const ok = statusCode === 0;
  const boostedUsers = ok
    ? parseNonNegInt(
        data.total_users !== undefined
          ? data.total_users
          : data.boosted_users !== undefined
            ? data.boosted_users
            : data.boostedUsers
      )
    : 0;

  return {
    ok,
    statusCode,
    boostedUsers,
  };
}

function sanitizeWindowParam(rawParam) {
  const src = rawParam && typeof rawParam === 'object' ? rawParam : {};
  const hwndStr = normalizeHwndKey(src.hwnd);
  const pidStr = normalizeHwndKey(src.pid);
  const out = {
    hwnd: hwndStr ? hwndStr : 0,
    pid: pidStr ? pidStr : 0,
    className: String(src.className || ''),
    executeName: String(src.executeName || ''),
    titleName: String(src.titleName || ''),
    iconBase64: '',
    windowSize: {
      x: Math.max(0, Number(src.windowSize && src.windowSize.x) || 0),
      y: Math.max(0, Number(src.windowSize && src.windowSize.y) || 0),
    },
  };
  if (typeof src.compatiable === 'boolean') out.compatiable = src.compatiable;
  if (typeof src.showCursor === 'boolean') out.showCursor = src.showCursor;
  if (typeof src.minimized === 'boolean') out.minimized = src.minimized;
  return out;
}

function resolveLiveWindowParam(savedPayload, enumeratedWindows) {
  const base = sanitizeWindowParam(savedPayload);
  const list = Array.isArray(enumeratedWindows) ? enumeratedWindows.filter(Boolean) : [];
  if (list.length === 0) {
    return { windowParam: base, matchedLive: false, reResolved: false };
  }

  const savedHwnd = normalizeHwndKey(base.hwnd);
  if (savedHwnd) {
    const exactHwnd = list.find((w) => normalizeHwndKey(w.hwnd) === savedHwnd);
    if (exactHwnd) {
      const merged = sanitizeWindowParam({
        ...base,
        ...exactHwnd,
        showCursor: base.showCursor !== undefined ? base.showCursor : exactHwnd.showCursor,
      });
      return { windowParam: merged, matchedLive: true, reResolved: false };
    }
  }

  const savedExe = normalizeExeBasename(base.executeName);
  const savedTitle = String(base.titleName || '').trim().toLowerCase();
  const savedClass = String(base.className || '').trim().toLowerCase();

  let candidates = savedExe
    ? list.filter((w) => normalizeExeBasename(w.executeName) === savedExe)
    : [];

  if (candidates.length === 0 && savedTitle.length >= 3 && savedClass) {
    candidates = list.filter(
      (w) =>
        String(w.className || '').trim().toLowerCase() === savedClass &&
        String(w.titleName || '').trim().toLowerCase() === savedTitle
    );
  }

  if (candidates.length === 0) {
    return { windowParam: base, matchedLive: false, reResolved: false };
  }

  let winner = null;
  if (savedTitle) {
    winner =
      candidates.find(
        (w) =>
          String(w.titleName || '').trim().toLowerCase() === savedTitle &&
          (!savedClass || String(w.className || '').trim().toLowerCase() === savedClass)
      ) ||
      candidates.find((w) => String(w.titleName || '').trim().toLowerCase() === savedTitle) ||
      candidates.find((w) => {
        const t = String(w.titleName || '').trim().toLowerCase();
        return t.length >= 3 && (t.includes(savedTitle) || savedTitle.includes(t));
      });
  }
  if (!winner && savedClass) {
    winner = candidates.find(
      (w) => String(w.className || '').trim().toLowerCase() === savedClass
    );
  }
  if (!winner) {
    winner = candidates[0];
  }

  const resolved = sanitizeWindowParam({
    ...base,
    ...winner,
    showCursor: base.showCursor !== undefined ? base.showCursor : winner.showCursor,
  });
  return {
    windowParam: resolved,
    matchedLive: true,
    reResolved: normalizeHwndKey(resolved.hwnd) !== savedHwnd,
  };
}

function analyzeBitmapPixels(bgraBuffer, width, height) {
  const w = Math.floor(Number(width) || 0);
  const h = Math.floor(Number(height) || 0);
  const totalPixels = w * h;
  if (
    w <= 0 ||
    h <= 0 ||
    !bgraBuffer ||
    !(Buffer.isBuffer(bgraBuffer) || bgraBuffer instanceof Uint8Array) ||
    bgraBuffer.length < totalPixels * 4
  ) {
    return {
      ok: false,
      width: Math.max(0, w),
      height: Math.max(0, h),
      nonBlackRatio: 0,
      meanLuma: 0,
    };
  }

  let nonBlackCount = 0;
  let lumaSum = 0;
  const byteLen = totalPixels * 4;

  for (let i = 0; i < byteLen; i += 4) {
    const b = bgraBuffer[i];
    const g = bgraBuffer[i + 1];
    const r = bgraBuffer[i + 2];
    const a = bgraBuffer[i + 3];
    if (a === 0) continue;

    const alphaScale = a === 255 ? 1 : a / 255;
    const luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) * alphaScale;
    lumaSum += luma;
    if (luma > 6.0 || r > 12 || g > 12 || b > 12) {
      nonBlackCount += 1;
    }
  }

  const nonBlackRatio = Number((nonBlackCount / totalPixels).toFixed(6));
  const meanLuma = Number((lumaSum / totalPixels).toFixed(3));
  const ok = Boolean(w >= 640 && nonBlackRatio > 0.05 && meanLuma > 3.0);

  return {
    ok,
    width: w,
    height: h,
    nonBlackRatio,
    meanLuma,
  };
}

function clampFinite(val, min, max, fallback) {
  const n = Number(val);
  if (!Number.isFinite(n)) return fallback;
  return Math.max(min, Math.min(max, n));
}

// Verified against TikTok LIVE Studio 1.41.2 (mediasdk_proto.json & 31530.7cbf40ea.js module 872069)
const VISUAL_FILTER_TYPE = Object.freeze({
  VISUAL_FILTER_NONE: 0,
  VISUAL_FILTER_CORNER: 1,
  VISUAL_FILTER_EDGE: 2,
  VISUAL_FILTER_OVERLAY: 3,
  VISUAL_FILTER_COLOR_ADJUST: 4,
  VISUAL_FILTER_CHROMA_KEY: 5,
  VISUAL_FILTER_HINT: 6,
  VISUAL_FILTER_COLOR_LUT: 7,
  VISUAL_FILTER_SHARPNESS: 8,
  VISUAL_FILTER_SCALE: 9,
  VISUAL_FILTER_SHAPE: 10,
  VISUAL_FILTER_SOURCE_SHAPE: 11,
});

function buildVisualFilterPayload(spec) {
  if (!spec || typeof spec !== 'object') return null;
  const kind = String(spec.kind || '').trim().toLowerCase();
  const enable = spec.enabled !== false;

  if (kind === 'chroma_key') {
    const color = Math.max(0, Math.min(0xffffff, Math.round(Number(spec.color ?? 0x00ff00) || 0x00ff00)));
    return {
      filterType: VISUAL_FILTER_TYPE.VISUAL_FILTER_CHROMA_KEY,
      visualFilter: {
        enable,
        chromaKeyFilter: {
          color,
          similarity: clampFinite(spec.similarity, 0, 100, 35),
          smoothness: clampFinite(spec.smoothness, 0, 100, 8),
          spill: clampFinite(spec.spill, 0, 100, 10),
          opacity: clampFinite(spec.opacity, 0, 100, 100),
          gamma: clampFinite(spec.gamma, -100, 100, 0),
          contrast: clampFinite(spec.contrast, -100, 100, 0),
          brightness: clampFinite(spec.brightness, -100, 100, 0),
        },
      },
    };
  }

  if (kind === 'color_correction') {
    return {
      filterType: VISUAL_FILTER_TYPE.VISUAL_FILTER_COLOR_ADJUST,
      visualFilter: {
        enable,
        colorAdjustFilter: {
          gamma: clampFinite(spec.gamma, -100, 100, 0),
          brightness: clampFinite(spec.brightness, -100, 100, 0),
          contrast: clampFinite(spec.contrast, -100, 100, 0),
          saturation: clampFinite(spec.saturation, -100, 100, 0),
          hueShift: clampFinite(spec.hueShift, -180, 180, 0),
          opacity: clampFinite(spec.opacity, 0, 100, 100),
          addColor: 0,
          mulColor: 0xffffff,
        },
      },
    };
  }

  if (kind === 'sharpen') {
    return {
      filterType: VISUAL_FILTER_TYPE.VISUAL_FILTER_SHARPNESS,
      visualFilter: {
        enable,
        sharpnessFilter: {
          sharpness: clampFinite(spec.sharpness, 0, 1, 0.08),
        },
      },
    };
  }

  if (kind === 'rounded_corners') {
    const r = clampFinite(spec.radius, 0, 500, 24);
    return {
      filterType: VISUAL_FILTER_TYPE.VISUAL_FILTER_CORNER,
      visualFilter: {
        enable,
        cornerFilter: {
          cornerInfo: { left: r, top: r, right: r, bottom: r },
          fixedRadius: true,
          referenceBorderWidth: false,
        },
      },
    };
  }

  if (kind === 'border') {
    const rgb = Math.max(0, Math.min(0xffffff, Math.round(Number(spec.color ?? 0xffffff) || 0xffffff)));
    const r = ((rgb >> 16) & 0xff) / 255;
    const g = ((rgb >> 8) & 0xff) / 255;
    const b = (rgb & 0xff) / 255;
    const a = clampFinite(spec.opacity, 0, 100, 100) / 100;
    return {
      filterType: VISUAL_FILTER_TYPE.VISUAL_FILTER_EDGE,
      visualFilter: {
        enable,
        edgeFilter: {
          edgeColor: { left: r, top: g, right: b, bottom: a },
          edgeWidth: clampFinite(spec.width, 0, 64, 4),
        },
      },
    };
  }

  if (kind === 'apply_lut') {
    const filePath = String(spec.filePath || '').trim();
    if (!filePath) return null;
    return {
      filterType: VISUAL_FILTER_TYPE.VISUAL_FILTER_COLOR_LUT,
      visualFilter: {
        enable,
        colorLutFilter: {
          filePath,
          amount: clampFinite(spec.amount, 0, 1, 1),
          passThroughAlpha: Boolean(spec.passThroughAlpha),
        },
      },
    };
  }

  return null;
}

function shouldUseMediaSdkSceneTransition({
  fromClientSceneId = '',
  toClientSceneId = '',
  fromLayoutMode = 0,
  toLayoutMode = 0,
  usingLayoutScene = false,
  hasActiveCanvas = false,
  transition = null,
} = {}) {
  if (!usingLayoutScene || !hasActiveCanvas) {
    return false;
  }
  const fromId = String(fromClientSceneId || '').trim();
  const toId = String(toClientSceneId || '').trim();
  if (!fromId || !toId || fromId === toId) {
    return false;
  }
  if (Number(fromLayoutMode) !== Number(toLayoutMode)) {
    return false;
  }
  return buildCanvasTransitionFilterPayload(transition || {}) !== null;
}

// Verified against ls_audio.AUDIO_MONITOR_TYPE & AudioSettingParam in mediasdk_proto.json
function normalizeAudioMonitorType(val) {
  const n = Number(val);
  if (n === 1 || n === 2 || n === 3) return n;
  const s = String(val || '').trim().toLowerCase();
  if (s === 'monitor_only' || s === 'device') return 2; // AUDIO_MONITOR_DEVICE
  if (s === 'monitor_and_output' || s === 'both') return 3; // AUDIO_MONITOR_STREAM_AND_DEVICE
  return 1; // AUDIO_MONITOR_STREAM (Monitor Off / Stream Only)
}

// Verified against ls_audio.AUDIO_AEC_OPTION in mediasdk_proto.json (0=CLOSE, 1=OPEN, 2=AUTO)
function normalizeAecOption(val) {
  if (typeof val === 'boolean') return val ? 1 : 0;
  const n = Number(val);
  if (n === 0 || n === 1 || n === 2) return n;
  const s = String(val || '').trim().toLowerCase();
  if (s === 'open' || s === 'on') return 1;
  if (s === 'auto') return 2;
  return 0;
}

function buildAudioSettingParam(ch = {}) {
  const param = {
    volume: clampFinite(ch.volume !== undefined ? ch.volume : 1, 0, 2, 1),
    mute: Boolean(ch.muted),
    syncOffset: Math.max(0, Math.min(5000, Math.round(Number(ch.syncOffsetMs) || 0))),
    downMixMono: Boolean(ch.mono),
    balanceing: clampFinite(ch.balance !== undefined ? ch.balance : 0, -1, 1, 0),
    monitorType: normalizeAudioMonitorType(ch.monitorType),
  };
  return param;
}

// Verified against ls_fav.CreateParam in mediasdk_proto.json & 26898.5f49eb22.js
function buildFavCreateParam(layer = {}) {
  const filePath = String(layer.imagePath || layer.mediaPath || (layer.payload && layer.payload.path) || '').trim();
  const loop = layer.mediaLoop !== false;
  const hardDecode = layer.mediaHardDecode !== false;
  const restart = Boolean(layer.mediaRestartOnActive);
  const volume = clampFinite(layer.mediaVolume !== undefined ? layer.mediaVolume : 1, 0, 2, 1);
  const mute = Boolean(layer.mediaMuted);
  return {
    materialParam: {
      path: filePath,
      loop,
    },
    enableHardDecode: hardDecode,
    restartWhenBecomeActive: restart,
    audioTrack: 1, // AUDIO_TRACK_0
    audioSetting: {
      volume,
      mute,
      syncOffset: 0,
      monitorType: 1, // AUDIO_MONITOR_STREAM
    },
  };
}

// Verified against 71972.3e6d1e71.js (STREAM_RECORD_FFMPEG = 2, START_RECORD = 1)
function buildRecordStreamConfig({
  streamId,
  outputPath,
  width = 1920,
  height = 1080,
  bitrateKbps = 8000,
  audioBitrateKbps = 160,
  preferredVideoCodec = '',
  preferredAudioCodec = 'FDK_AAC',
  availableVideoEncoders = [],
  availableAudioEncoders = [],
} = {}) {
  const cleanPath = String(outputPath || '').trim();
  if (!cleanPath) {
    throw new Error('Recording output path is required');
  }
  const resolvedVideo = resolveVideoEncoder(preferredVideoCodec, availableVideoEncoders);
  const resolvedAudio = resolveAudioEncoder(preferredAudioCodec, availableAudioEncoders);
  const vBitrate = Math.max(1500, Math.min(50000, Math.round(Number(bitrateKbps) || 8000)));
  const aBitrate = Math.max(64, Math.min(320, Math.round(Number(audioBitrateKbps) || 160)));
  const sid = String(streamId || `rec_${Date.now()}`);
  return {
    streamConfig: {
      videoModelId: 0,
      streamId: sid,
      streamInfo: {
        type: 2, // STREAM_RECORD_FFMPEG
        url: cleanPath,
      },
      codecId: resolvedVideo.codecId,
      audioTrack: 1, // AUDIO_TRACK_0
      videoCodec: {
        codecName: resolvedVideo.codecName,
        bitrate: vBitrate,
        codecParamJson: resolvedVideo.codecParamJson || '',
      },
      audioCodec: {
        codecName: resolvedAudio.codecName,
        bitrate: aBitrate,
      },
      strategy: {
        strategy: 1, // ABR_COMMON
        minBitrate: Math.max(1000, Math.round(vBitrate * 0.5)),
        offset: 0,
      },
    },
    resolvedVideo,
    resolvedAudio,
    width: Math.max(16, Math.round(Number(width) || 1920)),
    height: Math.max(16, Math.round(Number(height) || 1080)),
  };
}

// Verified against ls_canvasfilter.TransitionFilter in mediasdk_proto.json
function buildCanvasTransitionFilterPayload({ kind = 'cut', durationMs = 300, direction = 0, color = 0 } = {}) {
  const norm = String(kind || 'cut').trim().toLowerCase();
  const dur = Math.max(50, Math.min(5000, Math.round(Number(durationMs) || 300)));
  const dir = [0, 1, 2, 3].includes(Number(direction)) ? Number(direction) : 0;
  if (norm === 'cut' || norm === 'none') {
    return null;
  }
  if (norm === 'fade') {
    return {
      filterType: 1, // CANVAS_FILTER_TRANSITION
      canvasFilter: {
        enable: true,
        transitionFilter: {
          transitionType: 4, // TRANSITION_TYPE_FADE
          durationMs: dur,
          fadeTransition: { function: 3 },
        },
      },
    };
  }
  if (norm === 'slide') {
    return {
      filterType: 1,
      canvasFilter: {
        enable: true,
        transitionFilter: {
          transitionType: 1, // TRANSITION_TYPE_SLIDE
          durationMs: dur,
          slideTransition: { direction: dir, function: 3 },
        },
      },
    };
  }
  if (norm === 'swipe') {
    return {
      filterType: 1,
      canvasFilter: {
        enable: true,
        transitionFilter: {
          transitionType: 2, // TRANSITION_TYPE_SWIPE
          durationMs: dur,
          swipeTransition: { direction: dir, swipeType: 0, function: 3 },
        },
      },
    };
  }
  if (norm === 'fade_to_color' || norm === 'fade2color') {
    return {
      filterType: 1,
      canvasFilter: {
        enable: true,
        transitionFilter: {
          transitionType: 5, // TRANSITION_TYPE_FADE2COLOR
          durationMs: dur,
          fade2colorTransition: {
            color: Math.max(0, Math.min(0xffffff, Math.round(Number(color) || 0))),
            middleProgress: 0.5,
            function: 3,
          },
        },
      },
    };
  }
  return null;
}

function shouldUseMediaSdkSceneTransition({
  fromClientSceneId = '',
  toClientSceneId = '',
  fromLayoutMode = 0,
  toLayoutMode = 0,
  usingLayoutScene = false,
  hasActiveCanvas = false,
  transition = null,
} = {}) {
  if (!usingLayoutScene || !hasActiveCanvas) {
    return false;
  }
  const fromId = String(fromClientSceneId || '').trim();
  const toId = String(toClientSceneId || '').trim();
  if (!fromId || !toId || fromId === toId) {
    return false;
  }
  if (Number(fromLayoutMode) !== Number(toLayoutMode)) {
    return false;
  }
  return buildCanvasTransitionFilterPayload(transition || {}) !== null;
}

function createProtoCodec(protoJsonPath) {
  const raw = JSON.parse(fs.readFileSync(protoJsonPath, 'utf8'));
  const root = protobuf.Root.fromJSON(raw);

  const BaseRequest = root.lookupType('ls_base.Request');
  const BaseEvent = root.lookupType('ls_base.Event');

  function lookupMethodType(methodName, suffix) {
    return root.lookupType(`${methodName}.${suffix}`);
  }

  function encodeRpcCall(methodName, callId, paramsObj) {
    const ReqType = lookupMethodType(methodName, 'Request');
    const err = ReqType.verify(paramsObj || {});
    // Note: protobufjs verify can be strict on enum names vs numbers; create() handles coerced fields matching main-bundle.js
    void err;
    const reqMsg = ReqType.create(paramsObj || {});
    const serializedData = Buffer.from(ReqType.encode(reqMsg).finish());

    const headerMsg = BaseRequest.create({
      timestamp: Date.now(),
      callid: String(callId),
      version: 0,
      name: String(methodName),
      debugInfo: {
        printArgs: false,
        printCost: false,
        printDbgview: false,
        printLog: false,
        jsonBody: false,
      },
    });
    const requestHeader = Buffer.from(BaseRequest.encode(headerMsg).finish());
    return { requestHeader, serializedData };
  }

  function decodeResponsePayload(methodName, payloadBuf) {
    try {
      const RespType = lookupMethodType(methodName, 'Response');
      const decoded = RespType.decode(Buffer.from(payloadBuf));
      return RespType.toObject(decoded, PROTO_TO_OBJECT_OPTS);
    } catch {
      // Methods without a nested Response message return empty ack
      return {};
    }
  }

  function decodeBaseEvent(eventHeaderBuf) {
    const decoded = BaseEvent.decode(Buffer.from(eventHeaderBuf));
    return BaseEvent.toObject(decoded, PROTO_TO_OBJECT_OPTS);
  }

  function decodeEventPayload(eventName, payloadBuf) {
    if (!eventName || !payloadBuf || payloadBuf.length === 0) {
      return {};
    }
    try {
      const EvtType = root.lookupType(eventName);
      const decoded = EvtType.decode(Buffer.from(payloadBuf));
      return EvtType.toObject(decoded, PROTO_TO_OBJECT_OPTS);
    } catch {
      return {};
    }
  }

  return {
    root,
    encodeRpcCall,
    decodeResponsePayload,
    decodeBaseEvent,
    decodeEventPayload,
  };
}

async function dispatchRpcLine(rawLine, handlers) {
  let msg;
  try {
    msg = JSON.parse(rawLine);
  } catch (err) {
    return JSON.stringify({
      id: null,
      ok: false,
      result: null,
      error: `Invalid JSON: ${err instanceof Error ? err.message : String(err)}`,
    });
  }

  const id = msg && Object.prototype.hasOwnProperty.call(msg, 'id') ? msg.id : null;
  const method = msg && typeof msg.method === 'string' ? msg.method : '';
  const params = msg && typeof msg.params === 'object' && msg.params !== null ? msg.params : {};

  const fn = handlers[method];
  if (typeof fn !== 'function') {
    return JSON.stringify({
      id,
      ok: false,
      result: null,
      error: `Unknown RPC method: ${method}`,
    });
  }

  try {
    const result = await fn(params);
    return JSON.stringify({
      id,
      ok: true,
      result: result === undefined ? null : result,
      error: null,
    });
  } catch (err) {
    return JSON.stringify({
      id,
      ok: false,
      result: null,
      error: err instanceof Error ? err.message : String(err),
    });
  }
}

/**
 * Detects channels following Windows Default audio (`usesDefault === true`) whose live
 * system default device ID has changed (e.g., plugging in headphones/USB mic or switching
 * Windows default playback/recording device).
 */
function detectDefaultAudioChanges(channelEntries, defaultMicDevice, defaultSpeakerDevice) {
  const changes = [];
  const micId =
    defaultMicDevice && defaultMicDevice.id ? String(defaultMicDevice.id).trim() : '';
  const spkId =
    defaultSpeakerDevice && defaultSpeakerDevice.id
      ? String(defaultSpeakerDevice.id).trim()
      : '';

  for (const [clientAid, entry] of channelEntries || []) {
    if (!entry || !entry.usesDefault) continue;
    const kind = String(entry.kind || '').toLowerCase();
    if (kind === 'mic' && micId && String(entry.deviceId || '') !== micId) {
      changes.push({ clientAid, kind: 'mic', newDevice: defaultMicDevice, newDeviceId: micId });
    } else if (kind === 'speaker' && spkId && String(entry.deviceId || '') !== spkId) {
      changes.push({
        clientAid,
        kind: 'speaker',
        newDevice: defaultSpeakerDevice,
        newDeviceId: spkId,
      });
    }
  }
  return changes;
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/17507.154fdf0e.js, 97933.e38cb75f.js,
// 28732.2638f707.js, 40693.87793bf9.js, async/97291.67755e8f.js, async/8504.a255e9e0.js
const IM_SDK_VERSION_CODE = '300400';
const IM_WEBCAST_SDK_VERSION = '1.3.0';
const IM_MAX_INFLATE_BYTES = 8 * 1024 * 1024;

const IM_SOCIAL_ACTION = Object.freeze({
  FOLLOW: 1,
  UNFOLLOW: 2,
  SHARE: 3,
});

const IM_MEMBER_ACTION = Object.freeze({
  ENTER: 1,
  LEAVE: 2,
});

const WEBCAST_IM_PROTO_JSON = {
  nested: {
    webcast: {
      nested: {
        im: {
          nested: {
            PushHeader: {
              fields: {
                key: { type: 'string', id: 1 },
                value: { type: 'string', id: 2 },
              },
            },
            PushFrame: {
              fields: {
                seqid: { type: 'uint64', id: 1 },
                logid: { type: 'uint64', id: 2 },
                service: { type: 'uint64', id: 3 },
                method: { type: 'uint64', id: 4 },
                headers: { rule: 'repeated', type: 'PushHeader', id: 5 },
                payload_encoding: { type: 'string', id: 6 },
                payload_type: { type: 'string', id: 7 },
                payload: { type: 'bytes', id: 8 },
              },
            },
            Message: {
              fields: {
                method: { type: 'string', id: 1 },
                payload: { type: 'bytes', id: 2 },
                msg_id: { type: 'int64', id: 3 },
                msg_type: { type: 'int32', id: 4 },
              },
            },
            Response: {
              fields: {
                messages: { rule: 'repeated', type: 'Message', id: 1 },
                cursor: { type: 'string', id: 2 },
                fetch_interval: { type: 'int64', id: 3 },
                now: { type: 'int64', id: 4 },
                internal_ext: { type: 'string', id: 5 },
                fetch_type: { type: 'int32', id: 6 },
                route_params: { keyType: 'string', type: 'string', id: 7 },
                heartbeat_duration: { type: 'int64', id: 8 },
                need_ack: { type: 'bool', id: 9 },
                push_server: { type: 'string', id: 10 },
              },
            },
            Text: {
              fields: {
                key: { type: 'string', id: 1 },
                default_pattern: { type: 'string', id: 2 },
              },
            },
            Common: {
              fields: {
                method: { type: 'string', id: 1 },
                msg_id: { type: 'int64', id: 2 },
                room_id: { type: 'int64', id: 3 },
                create_time: { type: 'int64', id: 4 },
                describe: { type: 'string', id: 7 },
                display_text: { type: 'Text', id: 8 },
              },
            },
            // Verified against OG TikTok LIVE Studio 1.41.2 static/js/40693.87793bf9.js
            Image: {
              fields: {
                url_list: { rule: 'repeated', type: 'string', id: 1 },
                uri: { type: 'string', id: 2 },
              },
            },
            FollowInfo: {
              fields: {
                follow_status: { type: 'int64', id: 3 },
              },
            },
            PayGrade: {
              fields: {
                level: { type: 'int64', id: 6 },
              },
            },
            FansClubData: {
              fields: {
                club_name: { type: 'string', id: 1 },
                level: { type: 'int32', id: 2 },
              },
            },
            FansClub: {
              fields: {
                data: { type: 'FansClubData', id: 1 },
              },
            },
            User: {
              fields: {
                id: { type: 'int64', id: 1 },
                nickname: { type: 'string', id: 3 },
                avatar_thumb: { type: 'Image', id: 9 },
                avatar_medium: { type: 'Image', id: 10 },
                avatar_large: { type: 'Image', id: 11 },
                follow_info: { type: 'FollowInfo', id: 22 },
                pay_grade: { type: 'PayGrade', id: 23 },
                fans_club: { type: 'FansClub', id: 24 },
                display_id: { type: 'string', id: 38 },
              },
            },
            GiftStruct: {
              fields: {
                describe: { type: 'string', id: 2 },
                id: { type: 'int64', id: 5 },
                combo: { type: 'bool', id: 10 },
                type: { type: 'int32', id: 11 },
                diamond_count: { type: 'int32', id: 12 },
                name: { type: 'string', id: 16 },
              },
            },
            ChatMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                user: { type: 'User', id: 2 },
                content: { type: 'string', id: 3 },
              },
            },
            GiftMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                gift_id: { type: 'int64', id: 2 },
                group_count: { type: 'int64', id: 4 },
                repeat_count: { type: 'int64', id: 5 },
                combo_count: { type: 'int64', id: 6 },
                user: { type: 'User', id: 7 },
                repeat_end: { type: 'int32', id: 9 },
                group_id: { type: 'int64', id: 11 },
                gift: { type: 'GiftStruct', id: 15 },
              },
            },
            SocialMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                user: { type: 'User', id: 2 },
                share_type: { type: 'int64', id: 3 },
                action: { type: 'int64', id: 4 },
                follow_count: { type: 'int64', id: 6 },
                share_count: { type: 'int64', id: 8 },
              },
            },
            LikeMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                count: { type: 'int64', id: 2 },
                total: { type: 'int64', id: 3 },
                user: { type: 'User', id: 5 },
              },
            },
            MemberMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                user: { type: 'User', id: 2 },
                member_count: { type: 'int64', id: 3 },
                action: { type: 'int64', id: 10 },
                action_description: { type: 'string', id: 11 },
              },
            },
            RoomUserSeqMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                total: { type: 'int64', id: 3 },
                total_user: { type: 'int64', id: 7 },
              },
            },
            SubNotifyMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                user: { type: 'User', id: 2 },
                sub_month: { type: 'int64', id: 4 },
              },
            },
            EmoteChatMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                user: { type: 'User', id: 2 },
              },
            },
            RoomMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                content: { type: 'string', id: 2 },
                is_welcome: { type: 'bool', id: 7 },
              },
            },
            ControlMessage: {
              fields: {
                common: { type: 'Common', id: 1 },
                action: { type: 'int64', id: 2 },
                tips: { type: 'string', id: 3 },
              },
            },
          },
        },
      },
    },
  },
};

function safeNonNegInt(raw) {
  const n = Number(raw);
  if (!Number.isFinite(n) || n < 0) return 0;
  return Math.floor(n);
}

function scoreImageUrlFormat(urlStr) {
  try {
    const pathname = new URL(urlStr).pathname.toLowerCase();
    if (/\.(jpe?g|png)$/.test(pathname)) return 3;
    if (/\.(webp|gif)$/.test(pathname)) return 2;
    if (/\.(heic|heif|avif)$/.test(pathname)) return 0;
    return 1;
  } catch {
    return 0;
  }
}

function collectOrderedImageUrls(...imageObjs) {
  const candidates = [];
  const seen = new Set();
  let order = 0;
  for (const imgObj of imageObjs) {
    if (!imgObj || typeof imgObj !== 'object') continue;
    const list = Array.isArray(imgObj.url_list)
      ? imgObj.url_list
      : Array.isArray(imgObj.urlList)
        ? imgObj.urlList
        : [];
    for (const raw of list) {
      const u = String(raw || '').trim();
      if (!/^https:\/\//i.test(u) || seen.has(u)) continue;
      seen.add(u);
      candidates.push({ url: u, score: scoreImageUrlFormat(u), order: order++ });
    }
  }
  candidates.sort((a, b) => b.score - a.score || a.order - b.order);
  return candidates.slice(0, 4).map((c) => c.url);
}

function selectPreferredImageUrl(...imageObjs) {
  const ordered = collectOrderedImageUrls(...imageObjs);
  return ordered.length > 0 ? ordered[0] : '';
}

function extractFirstImageUrl(imgObj) {
  return selectPreferredImageUrl(imgObj);
}

function isSupportedRawAvatarBuffer(buf) {
  if (!buf || buf.length < 12) return false;
  // PNG: 89 50 4E 47 0D 0A 1A 0A
  if (
    buf[0] === 0x89 &&
    buf[1] === 0x50 &&
    buf[2] === 0x4e &&
    buf[3] === 0x47 &&
    buf[4] === 0x0d &&
    buf[5] === 0x0a &&
    buf[6] === 0x1a &&
    buf[7] === 0x0a
  ) {
    return true;
  }
  // JPEG: FF D8 FF
  if (buf[0] === 0xff && buf[1] === 0xd8 && buf[2] === 0xff) {
    return true;
  }
  // WebP: RIFF....WEBP
  if (
    buf[0] === 0x52 &&
    buf[1] === 0x49 &&
    buf[2] === 0x46 &&
    buf[3] === 0x46 &&
    buf[8] === 0x57 &&
    buf[9] === 0x45 &&
    buf[10] === 0x42 &&
    buf[11] === 0x50
  ) {
    return true;
  }
  return false;
}

function formatFanLevelRoman(level) {
  const n = safeNonNegInt(level);
  if (n <= 0) return '';
  const romans = ['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X'];
  return n < romans.length ? romans[n] : String(n);
}

function formatImUser(userObj) {
  if (!userObj || typeof userObj !== 'object') {
    return {
      userId: '',
      username: 'Viewer',
      displayId: '',
      avatarUrl: '',
      avatarUrls: [],
      isFollower: false,
      badgeLevel: 0,
      fanTier: '',
    };
  }
  const userId = String(userObj.id || '').trim();
  const displayId = String(userObj.displayId || userObj.display_id || '').trim();
  const nickname = String(userObj.nickname || '').trim();
  const username = nickname || displayId || 'Viewer';
  const avatarUrls = collectOrderedImageUrls(
    userObj.avatar_thumb || userObj.avatarThumb,
    userObj.avatar_medium || userObj.avatarMedium,
    userObj.avatar_large || userObj.avatarLarge
  );
  const avatarUrl = avatarUrls[0] || '';
  const followInfo = userObj.follow_info || userObj.followInfo || null;
  const followStatus = safeNonNegInt(
    followInfo && (followInfo.follow_status ?? followInfo.followStatus)
  );
  const payGrade = userObj.pay_grade || userObj.payGrade || null;
  const badgeLevel = safeNonNegInt(payGrade && payGrade.level);
  const fansClub = userObj.fans_club || userObj.fansClub || null;
  const fansLevel = safeNonNegInt(fansClub && fansClub.data && fansClub.data.level);
  return {
    userId,
    username,
    displayId,
    avatarUrl,
    avatarUrls,
    isFollower: followStatus >= 1,
    badgeLevel,
    fanTier: formatFanLevelRoman(fansLevel),
  };
}

function createWebcastImCodec() {
  const root = protobuf.Root.fromJSON(WEBCAST_IM_PROTO_JSON);
  const PushFrame = root.lookupType('webcast.im.PushFrame');
  const Response = root.lookupType('webcast.im.Response');
  const ChatMessage = root.lookupType('webcast.im.ChatMessage');
  const GiftMessage = root.lookupType('webcast.im.GiftMessage');
  const SocialMessage = root.lookupType('webcast.im.SocialMessage');
  const LikeMessage = root.lookupType('webcast.im.LikeMessage');
  const MemberMessage = root.lookupType('webcast.im.MemberMessage');
  const RoomUserSeqMessage = root.lookupType('webcast.im.RoomUserSeqMessage');
  const SubNotifyMessage = root.lookupType('webcast.im.SubNotifyMessage');
  const EmoteChatMessage = root.lookupType('webcast.im.EmoteChatMessage');
  const RoomMessage = root.lookupType('webcast.im.RoomMessage');
  const ControlMessage = root.lookupType('webcast.im.ControlMessage');

  const toObjOpts = { longs: String, defaults: false, arrays: true, objects: true };

  function decodeResponse(buf) {
    if (!buf || buf.length === 0) return null;
    const u8 = Buffer.isBuffer(buf) ? buf : Buffer.from(buf);
    const decoded = Response.decode(u8);
    const obj = Response.toObject(decoded, { ...toObjOpts, bytes: Buffer });
    return {
      messages: Array.isArray(obj.messages) ? obj.messages : [],
      cursor: String(obj.cursor || ''),
      fetchInterval: safeNonNegInt(obj.fetch_interval || obj.fetchInterval || 1000),
      now: safeNonNegInt(obj.now || 0),
      internalExt: String(obj.internal_ext || obj.internalExt || ''),
      fetchType: safeNonNegInt(obj.fetch_type || obj.fetchType || 0),
      routeParams:
        obj.route_params && typeof obj.route_params === 'object'
          ? obj.route_params
          : obj.routeParams && typeof obj.routeParams === 'object'
            ? obj.routeParams
            : {},
      heartbeatDuration: safeNonNegInt(obj.heartbeat_duration || obj.heartbeatDuration || 10000),
      needAck: Boolean(obj.need_ack || obj.needAck),
      pushServer: String(obj.push_server || obj.pushServer || '').trim(),
    };
  }

  function decodePushFrame(buf) {
    if (!buf || buf.length === 0) return null;
    const u8 = Buffer.isBuffer(buf) ? buf : Buffer.from(buf);
    const frameMsg = PushFrame.decode(u8);
    const frameObj = PushFrame.toObject(frameMsg, { ...toObjOpts, bytes: Buffer });
    const headers = {};
    for (const h of Array.isArray(frameObj.headers) ? frameObj.headers : []) {
      if (h && h.key) {
        headers[String(h.key)] = String(h.value || '');
      }
    }
    const payloadType = String(frameObj.payload_type || frameObj.payloadType || '');
    const rawPayload = frameObj.payload ? Buffer.from(frameObj.payload) : Buffer.alloc(0);
    let response = null;
    let compressed = false;

    if (payloadType === 'msg' && rawPayload.length > 0) {
      let body = rawPayload;
      if (headers.compress_type === 'gzip') {
        compressed = true;
        body = zlib.gunzipSync(rawPayload, { maxOutputLength: IM_MAX_INFLATE_BYTES });
      }
      response = decodeResponse(body);
    }

    return {
      seqid: String(frameObj.seqid || '0'),
      logid: String(frameObj.logid || '0'),
      payloadType,
      headers,
      compressed,
      response,
    };
  }

  function encodeAckFrame(logid, internalExt) {
    const msg = PushFrame.create({
      logid: String(logid || '0'),
      payload_type: 'ack',
      payload: Buffer.from(String(internalExt || ''), 'utf8'),
    });
    return Buffer.from(PushFrame.encode(msg).finish());
  }

  function encodeHeartbeatFrame() {
    const msg = PushFrame.create({ payload_type: 'hb' });
    return Buffer.from(PushFrame.encode(msg).finish());
  }

  function normalizeImMessages(messages) {
    const events = [];
    let viewerCount = null;
    let totalLikes = null;

    for (const item of Array.isArray(messages) ? messages : []) {
      if (!item || !item.method || !item.payload) continue;
      const method = String(item.method);
      const payloadBuf = Buffer.isBuffer(item.payload) ? item.payload : Buffer.from(item.payload);
      const outerMsgId = String(item.msg_id || item.msgId || '');

      try {
        if (method === 'WebcastChatMessage') {
          const o = ChatMessage.toObject(ChatMessage.decode(payloadBuf), toObjOpts);
          const content = String(o.content || '').trim();
          if (!content) continue;
          const user = formatImUser(o.user);
          const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
          events.push({
            kind: 'chat',
            msgId,
            ...user,
            text: content,
            timestampMs: safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now(),
          });
        } else if (method === 'WebcastGiftMessage') {
          const o = GiftMessage.toObject(GiftMessage.decode(payloadBuf), toObjOpts);
          const user = formatImUser(o.user);
          const gift = o.gift && typeof o.gift === 'object' ? o.gift : {};
          const giftId = String(o.gift_id || o.giftId || gift.id || '');
          const giftName = String(gift.name || gift.describe || `Gift #${giftId || '?'}`).trim();
          const repeatCount = Math.max(
            1,
            safeNonNegInt(o.repeat_count || o.repeatCount),
            safeNonNegInt(o.combo_count || o.comboCount)
          );
          const diamondEach = safeNonNegInt(gift.diamond_count || gift.diamondCount);
          const repeatEnd = safeNonNegInt(o.repeat_end || o.repeatEnd);
          const isCombo = Boolean(gift.combo);
          const groupId = String(o.group_id || o.groupId || '');
          const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
          events.push({
            kind: 'gift',
            msgId,
            ...user,
            giftId,
            giftName,
            count: repeatCount,
            diamonds: diamondEach * repeatCount,
            repeatEnd: repeatEnd !== 0,
            isCombo,
            groupId,
            text: `sent ${giftName}`,
            timestampMs: safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now(),
          });
        } else if (method === 'WebcastSocialMessage') {
          const o = SocialMessage.toObject(SocialMessage.decode(payloadBuf), toObjOpts);
          const action = safeNonNegInt(o.action);
          const user = formatImUser(o.user);
          const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
          const ts = safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now();
          if (action === IM_SOCIAL_ACTION.FOLLOW) {
            events.push({
              kind: 'follow',
              msgId,
              ...user,
              count: safeNonNegInt(o.follow_count || o.followCount),
              text: 'followed the host',
              timestampMs: ts,
            });
          } else if (action === IM_SOCIAL_ACTION.SHARE) {
            events.push({
              kind: 'share',
              msgId,
              ...user,
              count: safeNonNegInt(o.share_count || o.shareCount),
              text: 'shared the LIVE',
              timestampMs: ts,
            });
          }
        } else if (method === 'WebcastLikeMessage') {
          const o = LikeMessage.toObject(LikeMessage.decode(payloadBuf), toObjOpts);
          const user = formatImUser(o.user);
          const count = Math.max(1, safeNonNegInt(o.count));
          const total = safeNonNegInt(o.total);
          if (total > 0) totalLikes = total;
          const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
          events.push({
            kind: 'like',
            msgId,
            ...user,
            count,
            totalLikes: total,
            text: 'liked the LIVE',
            timestampMs: safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now(),
          });
        } else if (method === 'WebcastMemberMessage') {
          const o = MemberMessage.toObject(MemberMessage.decode(payloadBuf), toObjOpts);
          const action = safeNonNegInt(o.action);
          const memberCount = safeNonNegInt(o.member_count || o.memberCount);
          if (memberCount > 0 && viewerCount === null) viewerCount = memberCount;
          if (action === IM_MEMBER_ACTION.ENTER) {
            const user = formatImUser(o.user);
            const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
            events.push({
              kind: 'join',
              msgId,
              ...user,
              count: memberCount,
              text: 'joined',
              timestampMs: safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now(),
            });
          }
        } else if (method === 'WebcastRoomUserSeqMessage') {
          const o = RoomUserSeqMessage.toObject(RoomUserSeqMessage.decode(payloadBuf), toObjOpts);
          viewerCount = safeNonNegInt(o.total);
        } else if (method === 'WebcastSubNotifyMessage') {
          const o = SubNotifyMessage.toObject(SubNotifyMessage.decode(payloadBuf), toObjOpts);
          const user = formatImUser(o.user);
          const subMonth = Math.max(1, safeNonNegInt(o.sub_month || o.subMonth));
          const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
          events.push({
            kind: 'subscribe',
            msgId,
            ...user,
            count: subMonth,
            text: subMonth > 1 ? `subscribed (${subMonth} months)` : 'subscribed',
            timestampMs: safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now(),
          });
        } else if (method === 'WebcastEmoteChatMessage') {
          const o = EmoteChatMessage.toObject(EmoteChatMessage.decode(payloadBuf), toObjOpts);
          const user = formatImUser(o.user);
          const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
          events.push({
            kind: 'chat',
            msgId,
            ...user,
            text: '[Emote]',
            timestampMs: safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now(),
          });
        } else if (method === 'WebcastRoomMessage') {
          const o = RoomMessage.toObject(RoomMessage.decode(payloadBuf), toObjOpts);
          const content = String(o.content || (o.common && o.common.describe) || '').trim();
          if (!content) continue;
          const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
          events.push({
            kind: 'system',
            msgId,
            userId: '',
            username: 'TikTok LIVE',
            displayId: '',
            text: content,
            timestampMs: safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now(),
          });
        } else if (method === 'WebcastControlMessage') {
          const o = ControlMessage.toObject(ControlMessage.decode(payloadBuf), toObjOpts);
          const tips = String(o.tips || '').trim();
          const action = safeNonNegInt(o.action);
          const msgId = String((o.common && (o.common.msg_id || o.common.msgId)) || outerMsgId);
          if (tips) {
            events.push({
              kind: 'system',
              msgId,
              userId: '',
              username: 'TikTok LIVE',
              displayId: '',
              count: action,
              text: tips,
              timestampMs: safeNonNegInt(o.common && (o.common.create_time || o.common.createTime)) || Date.now(),
            });
          }
        }
      } catch {
        // Skip malformed individual sub-message without breaking the rest of the frame
      }
    }

    return { events, viewerCount, totalLikes };
  }

  return {
    root,
    PushFrame,
    Response,
    ChatMessage,
    GiftMessage,
    SocialMessage,
    LikeMessage,
    MemberMessage,
    RoomUserSeqMessage,
    SubNotifyMessage,
    RoomMessage,
    decodeResponse,
    decodePushFrame,
    encodeAckFrame,
    encodeHeartbeatFrame,
    normalizeImMessages,
  };
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/async/97291.67755e8f.js + async/8504.a255e9e0.js
function buildImFetchUrl({
  host = 'https://webcast.tiktokv.com',
  roomId,
  deviceId = '',
  cursor = '',
  internalExt = '',
  fetchRule = 1,
  lastRtt = '0',
  tz = 'UTC',
  locale = 'en-US',
} = {}) {
  const cleanHost = String(host || 'https://webcast.tiktokv.com').replace(/\/+$/, '');
  const u = new URL(`${cleanHost}/webcast/im/fetch/`);
  const did = String(deviceId || '').trim();
  const params = {
    aid: '8311',
    app_name: 'tiktok_live_studio',
    channel: 'studio',
    live_id: '12',
    device_platform: 'web',
    sup_ws_ds_opt: '1',
    version_code: IM_SDK_VERSION_CODE,
    resp_content_type: 'protobuf',
    did_rule: did ? '0' : '3',
    device_id: did,
    identity: 'anchor',
    room_id: String(roomId || '').trim(),
    fetch_rule: String(fetchRule || 1),
    cursor: String(cursor || ''),
    internal_ext: String(internalExt || ''),
    last_rtt: String(lastRtt ?? '0'),
    app_language: 'en',
    browser_language: String(locale || 'en-US'),
    tz_name: String(tz || 'UTC'),
  };
  for (const [k, v] of Object.entries(params)) {
    u.searchParams.set(k, v);
  }
  return u.toString();
}

function buildImWebSocketUrl({
  pushServer,
  routeParams = {},
  roomId,
  deviceId = '',
  cursor = '',
  internalExt = '',
} = {}) {
  const base = String(pushServer || '').trim();
  if (!base) return '';
  const u = new URL(base);
  const query = {
    app_name: 'tiktok_live_studio',
    aid: '8311',
    channel: 'studio',
    live_id: '12',
    sup_ws_ds_opt: '1',
    version_code: IM_SDK_VERSION_CODE,
    webcast_sdk_version: IM_WEBCAST_SDK_VERSION,
    update_version_code: IM_WEBCAST_SDK_VERSION,
    compress: 'gzip',
    identity: 'anchor',
    room_id: String(roomId || '').trim(),
    device_id: String(deviceId || '').trim(),
    cursor: String(cursor || ''),
    internal_ext: String(internalExt || ''),
    ...(routeParams && typeof routeParams === 'object' ? routeParams : {}),
  };
  for (const [k, v] of Object.entries(query)) {
    if (v !== undefined && v !== null) {
      u.searchParams.set(k, String(v));
    }
  }
  return u.toString();
}

// Provenance: TikTok LIVE Studio 1.41.2 static/js/36399.62a12b47.js (/webcast/room/chat/)
function buildRoomChatPayload({ roomId, content, nowMs = Date.now() } = {}) {
  const rid = String(roomId || '').trim();
  const text = String(content || '').trim();
  if (!rid) throw new Error('room_id is required');
  if (!text) throw new Error('content is required');
  return {
    room_id: rid,
    content: text,
    client_start_timestamp_millisecond: Math.floor(Number(nowMs) || Date.now()),
  };
}

function verifyPipeHelloLine(line, expectedSecret) {
  if (typeof line !== 'string' || typeof expectedSecret !== 'string' || !expectedSecret) {
    return false;
  }
  let parsed;
  try {
    parsed = JSON.parse(line);
  } catch {
    return false;
  }
  if (!parsed || typeof parsed !== 'object' || typeof parsed.hello !== 'string') {
    return false;
  }
  const actualBuf = Buffer.from(parsed.hello, 'utf8');
  const expectedBuf = Buffer.from(expectedSecret, 'utf8');
  if (actualBuf.length !== expectedBuf.length) {
    return false;
  }
  return crypto.timingSafeEqual(actualBuf, expectedBuf);
}

function createAuthenticatedPipeServers({
  reqPipe,
  resPipe,
  secret,
  handshakeTimeoutMs = 5000,
  onBothReady = () => {},
  onRpcLine = () => {},
  onReqDisconnect = () => {},
} = {}) {
  let resAuthedSocket = null;
  let reqAuthedSocket = null;
  let bothReady = false;
  const pendingRpcLines = [];

  const maybeActivate = () => {
    if (bothReady || !resAuthedSocket || !reqAuthedSocket) {
      return;
    }
    bothReady = true;
    onBothReady(resAuthedSocket);
    while (pendingRpcLines.length > 0) {
      const queued = pendingRpcLines.shift();
      onRpcLine(queued);
    }
  };

  const resServer = net.createServer((sock) => {
    if (resAuthedSocket) {
      sock.destroy();
      return;
    }
    let buf = '';
    let authed = false;
    sock.setEncoding('utf8');
    const timer = setTimeout(() => {
      if (!authed && !sock.destroyed) {
        sock.destroy();
      }
    }, handshakeTimeoutMs);
    if (typeof timer.unref === 'function') {
      timer.unref();
    }

    sock.on('data', (chunk) => {
      if (authed) return;
      buf += chunk;
      const nl = buf.indexOf('\n');
      if (nl < 0) {
        if (buf.length > 4096) {
          clearTimeout(timer);
          sock.destroy();
        }
        return;
      }
      clearTimeout(timer);
      const helloLine = buf.slice(0, nl).trim();
      buf = '';
      if (resAuthedSocket || !verifyPipeHelloLine(helloLine, secret)) {
        sock.destroy();
        return;
      }
      authed = true;
      resAuthedSocket = sock;
      resServer.close();
      maybeActivate();
    });

    sock.on('close', () => {
      clearTimeout(timer);
    });
    sock.on('error', () => {
      clearTimeout(timer);
    });
  });

  const reqServer = net.createServer((sock) => {
    if (reqAuthedSocket) {
      sock.destroy();
      return;
    }
    let buf = '';
    let authed = false;
    sock.setEncoding('utf8');
    const timer = setTimeout(() => {
      if (!authed && !sock.destroyed) {
        sock.destroy();
      }
    }, handshakeTimeoutMs);
    if (typeof timer.unref === 'function') {
      timer.unref();
    }

    sock.on('data', (chunk) => {
      buf += chunk;
      if (!authed && buf.indexOf('\n') < 0 && buf.length > 4096) {
        clearTimeout(timer);
        sock.destroy();
        return;
      }
      let nl;
      while ((nl = buf.indexOf('\n')) >= 0) {
        const line = buf.slice(0, nl).trim();
        buf = buf.slice(nl + 1);
        if (!authed) {
          clearTimeout(timer);
          if (reqAuthedSocket || !verifyPipeHelloLine(line, secret)) {
            sock.destroy();
            return;
          }
          authed = true;
          reqAuthedSocket = sock;
          reqServer.close();
          maybeActivate();
          continue;
        }
        if (!line) continue;
        if (bothReady) {
          onRpcLine(line);
        } else {
          pendingRpcLines.push(line);
        }
      }
    });

    sock.on('close', () => {
      clearTimeout(timer);
      if (authed && sock === reqAuthedSocket) {
        onReqDisconnect();
      }
    });
    sock.on('error', () => {
      clearTimeout(timer);
      if (authed && sock === reqAuthedSocket) {
        onReqDisconnect();
      }
    });
  });

  resServer.listen(resPipe);
  reqServer.listen(reqPipe);

  return {
    resServer,
    reqServer,
    getResSocket: () => resAuthedSocket,
    getReqSocket: () => reqAuthedSocket,
    isBothReady: () => bothReady,
    closeAll: () => {
      try {
        resServer.close();
      } catch {}
      try {
        reqServer.close();
      } catch {}
      if (resAuthedSocket && !resAuthedSocket.destroyed) {
        resAuthedSocket.destroy();
      }
      if (reqAuthedSocket && !reqAuthedSocket.destroyed) {
        reqAuthedSocket.destroy();
      }
    },
  };
}

function validateBrowserSourceUrl(raw) {
  const s = String(raw || '').trim();
  if (!s) return null;
  try {
    const u = new URL(s);
    if (u.protocol !== 'http:' && u.protocol !== 'https:') {
      return null;
    }
    return u.toString();
  } catch {
    return null;
  }
}

function isAllowedBrowserNavigationUrl(raw) {
  return validateBrowserSourceUrl(raw) !== null;
}

// Strips query strings, fragments, and embedded credentials from URLs before logging so overlay
// tokens (e.g. Saweria streamKey, SociaBuzz params) never leak to debug logs or events.
function redactUrl(raw) {
  const s = String(raw === undefined || raw === null ? '' : raw).trim();
  if (!s) return '';
  try {
    const u = new URL(s);
    if (u.protocol === 'http:' || u.protocol === 'https:') {
      return `${u.origin}${u.pathname}`;
    }
    return `${u.protocol}[redacted]`;
  } catch {
    return '[invalid-url]';
  }
}

function redactInlineUrls(text) {
  return String(text === undefined || text === null ? '' : text).replace(
    /https?:\/\/[^\s"'<>)\]]+/gi,
    (match) => redactUrl(match)
  );
}

// Must stay in lockstep with `sanitize_browser_layer_id` in
// `crates/studio-app/src/obs_model/scene.rs` (tested with identical vectors on both sides).
function sanitizeBrowserLayerId(clientId) {
  const cleaned = String(clientId === undefined || clientId === null ? '' : clientId)
    .replace(/[^A-Za-z0-9_-]/gu, '_')
    .slice(0, 48);
  return cleaned || 'browser';
}

function clampBrowserSourceDimensions(rawWidth, rawHeight) {
  const width = Math.max(160, Math.min(1920, Math.round(Number(rawWidth) || 800)));
  const height = Math.max(90, Math.min(1920, Math.round(Number(rawHeight) || 600)));
  return { width, height };
}

function escapeRegExp(str) {
  return String(str).replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

// Removes Electron and app-name tokens from the real session User-Agent so the
// genuine Chromium version is preserved instead of spoofing a hardcoded Chrome version.
function sanitizeBrowserUserAgent(rawUa, appName = '') {
  let ua = String(rawUa || '').trim();
  if (!ua) return '';
  ua = ua.replace(/\s*Electron\/\S+/gi, '');
  ua = ua.replace(/\s*TikTok(?:\s*LIVE\s*Studio(?:\s*Lite)?)?\/\S+/gi, '');
  const trimmedApp = String(appName || '').trim();
  if (trimmedApp) {
    const compactApp = trimmedApp.replace(/\s+/g, '');
    for (const token of new Set([trimmedApp, compactApp])) {
      if (!token) continue;
      const re = new RegExp(`\\s*${escapeRegExp(token)}\\/\\S+`, 'gi');
      ua = ua.replace(re, '');
    }
  }
  return ua.replace(/\s{2,}/g, ' ').trim();
}

// Detects solid opaque white BGRA frames produced during initial Chromium offscreen navigation
// before transparent background styles take effect, so they never flash white on stream/preview.
function isSolidOpaqueWhiteBgra(bgra, width, height) {
  if (!bgra || width <= 0 || height <= 0 || bgra.length < width * height * 4) {
    return false;
  }
  const stepX = Math.max(1, Math.floor(width / 24));
  const stepY = Math.max(1, Math.floor(height / 24));
  let sampled = 0;
  let whiteCount = 0;
  for (let y = 0; y < height; y += stepY) {
    const rowOff = y * width * 4;
    for (let x = 0; x < width; x += stepX) {
      const idx = rowOff + x * 4;
      sampled += 1;
      if (bgra[idx] >= 250 && bgra[idx + 1] >= 250 && bgra[idx + 2] >= 250 && bgra[idx + 3] >= 250) {
        whiteCount += 1;
      }
    }
  }
  return sampled > 0 && whiteCount / sampled >= 0.98;
}

function buildSceneLayerSignature(layer) {
  const normKind = String((layer && layer.kind) || 'monitor').trim().toLowerCase();
  const payload = layer && layer.payload && typeof layer.payload === 'object' ? layer.payload : null;
  return JSON.stringify({
    kind: normKind,
    sourceKey: (layer && layer.sourceKey) || '',
    imagePath: (layer && layer.imagePath) || '',
    mediaPath: (layer && layer.mediaPath) || '',
    mediaLoop: !layer || layer.mediaLoop !== false,
    mediaHardDecode: !layer || layer.mediaHardDecode !== false,
    mediaRestartOnActive: Boolean(layer && layer.mediaRestartOnActive),
    showCursor: !layer || layer.showCursor !== false,
    forceWinrt: !layer || layer.forceWinrt !== false,
    forbidGameInject: Boolean(layer && layer.forbidGameInject),
    browserUrl:
      normKind === 'browser' ? String((payload && payload.url) || (layer && layer.sourceKey) || '') : '',
    browserMuted: normKind === 'browser' ? Boolean(payload && payload.muted) : false,
    browserCss: normKind === 'browser' ? String((payload && payload.customCss) || '') : '',
    browserDims:
      normKind === 'browser'
        ? `${Number(layer && layer.sourceWidth) || 800}x${Number(layer && layer.sourceHeight) || 600}@${Number(layer && layer.cameraFps) || 20}`
        : '',
  });
}

const BROWSER_FRAME_ARTIFACT_SUFFIXES = Object.freeze([
  '_0.png',
  '_1.png',
  '_latest.png',
  '_latest.png.tmp',
  '_debug.log',
]);

const MANAGED_BROWSER_FRAME_FILE_RE =
  /^browser_[A-Za-z0-9_-]{1,48}_(?:0\.png|1\.png|latest\.png|latest\.png\.tmp|debug\.log)$/;

const BROWSER_FRAME_STALE_MAX_AGE_MS = 7 * 24 * 60 * 60 * 1000;

function browserFrameArtifactFilenames(clientId) {
  const safeId = sanitizeBrowserLayerId(clientId);
  return BROWSER_FRAME_ARTIFACT_SUFFIXES.map((suffix) => `browser_${safeId}${suffix}`);
}

function isManagedBrowserFrameFile(filename) {
  return typeof filename === 'string' && MANAGED_BROWSER_FRAME_FILE_RE.test(filename);
}

function deleteBrowserFrameFiles(frameDir, clientId, onError) {
  if (!frameDir) return [];
  const removed = [];
  for (const name of browserFrameArtifactFilenames(clientId)) {
    const fullPath = path.join(frameDir, name);
    try {
      fs.unlinkSync(fullPath);
      removed.push(name);
    } catch (err) {
      if (err && err.code === 'ENOENT') continue;
      if (typeof onError === 'function') {
        onError(name, err);
      }
    }
  }
  return removed;
}

function cleanupStaleBrowserFrameFiles(
  frameDir,
  nowMs = Date.now(),
  maxAgeMs = BROWSER_FRAME_STALE_MAX_AGE_MS,
  onError
) {
  const deleted = [];
  const kept = [];
  if (!frameDir || !fs.existsSync(frameDir)) {
    return { deleted, kept };
  }
  let entries;
  try {
    entries = fs.readdirSync(frameDir, { withFileTypes: true });
  } catch (err) {
    if (typeof onError === 'function') onError(frameDir, err);
    return { deleted, kept };
  }
  const cutoff = nowMs - Math.max(0, Number(maxAgeMs) || 0);
  for (const entry of entries) {
    // Only consider direct regular files inside browser_frames; never touch directories or symlinks.
    if (!entry.isFile()) continue;
    if (!isManagedBrowserFrameFile(entry.name)) {
      kept.push(entry.name);
      continue;
    }
    const fullPath = path.join(frameDir, entry.name);
    try {
      const st = fs.lstatSync(fullPath);
      if (!st.isFile()) continue;
      if (st.mtimeMs < cutoff) {
        fs.unlinkSync(fullPath);
        deleted.push(entry.name);
      } else {
        kept.push(entry.name);
      }
    } catch (err) {
      if (err && err.code === 'ENOENT') continue;
      if (typeof onError === 'function') onError(entry.name, err);
    }
  }
  return { deleted, kept };
}

const CONSOLE_MESSAGE_LEVELS = Object.freeze({
  0: 'verbose',
  1: 'info',
  2: 'warn',
  3: 'error',
});

// Supports both legacy Electron `console-message` signature (event, level, message, line, sourceId)
// and newer Electron object signature (eventWithLevelAndMessage).
function normalizeConsoleMessageArgs(event, level, message, line, sourceId) {
  let rawLevel = level;
  let rawMessage = message;
  let rawLine = line;
  let rawSourceId = sourceId;

  if (
    rawMessage === undefined &&
    event &&
    typeof event === 'object' &&
    ('message' in event || 'level' in event)
  ) {
    rawLevel = event.level;
    rawMessage = event.message;
    rawLine = event.lineNumber !== undefined ? event.lineNumber : event.line;
    rawSourceId = event.sourceId;
  }

  let levelName;
  if (typeof rawLevel === 'number' && Number.isFinite(rawLevel)) {
    levelName = CONSOLE_MESSAGE_LEVELS[rawLevel] || String(rawLevel);
  } else {
    const s = String(rawLevel === undefined || rawLevel === null ? 'info' : rawLevel)
      .trim()
      .toLowerCase();
    levelName = s === 'warning' ? 'warn' : s || 'info';
  }

  const parsedLine = Number(rawLine);
  return {
    level: levelName,
    message: String(rawMessage === undefined || rawMessage === null ? '' : rawMessage),
    line: Number.isFinite(parsedLine) && parsedLine >= 0 ? Math.trunc(parsedLine) : 0,
    sourceId: String(rawSourceId === undefined || rawSourceId === null ? '' : rawSourceId),
  };
}

const BROWSER_DEBUG_LOG_MAX_BYTES = 1024 * 1024;
const BROWSER_DEBUG_LOG_KEEP_BYTES = 256 * 1024;
const BROWSER_DEBUG_LOG_TRUNCATED_HEADER = Buffer.from('[log truncated]\n', 'utf8');

function truncateDebugLogBuffer(
  buf,
  maxBytes = BROWSER_DEBUG_LOG_MAX_BYTES,
  keepBytes = BROWSER_DEBUG_LOG_KEEP_BYTES
) {
  const input = Buffer.isBuffer(buf) ? buf : Buffer.from(String(buf || ''), 'utf8');
  if (input.length <= maxBytes) {
    return null;
  }
  const safeKeep = Math.max(0, Math.min(keepBytes, maxBytes - BROWSER_DEBUG_LOG_TRUNCATED_HEADER.length));
  let tail = safeKeep > 0 ? input.subarray(Math.max(0, input.length - safeKeep)) : Buffer.alloc(0);
  const firstNl = tail.indexOf(0x0a);
  if (firstNl >= 0 && firstNl + 1 < tail.length) {
    tail = tail.subarray(firstNl + 1);
  }
  return Buffer.concat([BROWSER_DEBUG_LOG_TRUNCATED_HEADER, tail]);
}

function buildBrowserVisibilityOverrideScript() {
  return `(() => {
    try {
      const before = typeof document !== 'undefined' ? String(document.visibilityState) : 'unknown';
      const defineVisible = (target) => {
        if (!target) return;
        try {
          Object.defineProperty(target, 'visibilityState', {
            configurable: true,
            get: () => 'visible',
          });
        } catch {}
        try {
          Object.defineProperty(target, 'hidden', {
            configurable: true,
            get: () => false,
          });
        } catch {}
        try {
          Object.defineProperty(target, 'webkitVisibilityState', {
            configurable: true,
            get: () => 'visible',
          });
        } catch {}
        try {
          Object.defineProperty(target, 'webkitHidden', {
            configurable: true,
            get: () => false,
          });
        } catch {}
        try {
          Object.defineProperty(target, 'hasFocus', {
            configurable: true,
            value: () => true,
          });
        } catch {}
      };
      defineVisible(typeof Document !== 'undefined' ? Document.prototype : null);
      defineVisible(typeof document !== 'undefined' ? document : null);
      if (typeof document !== 'undefined' && typeof Event === 'function') {
        try {
          document.dispatchEvent(new Event('visibilitychange'));
        } catch {}
      }
      return {
        before,
        after: typeof document !== 'undefined' ? String(document.visibilityState) : 'unknown',
        hidden: typeof document !== 'undefined' ? Boolean(document.hidden) : null,
        hasFocus:
          typeof document !== 'undefined' && typeof document.hasFocus === 'function'
            ? Boolean(document.hasFocus())
            : null,
      };
    } catch (e) {
      return { before: 'error', after: 'error', hidden: null, hasFocus: null, error: String(e) };
    }
  })();`;
}

// OBS / studio-app stores scene layers bottom-to-top (`layers[len-1]` is the top row in Sources
// and renders on top). MediaSDK `ls_layout.ResetOrder` expects front-to-back (`visualIds[0]`
// renders on top), so we reverse before sending.
function orderVisualIdsTopToBottom(bottomToTopIds) {
  if (!Array.isArray(bottomToTopIds)) return [];
  return [...bottomToTopIds].reverse();
}

module.exports = {
  BLOAT_EXCLUSIONS,
  PROTO_TO_OBJECT_OPTS,
  DEFAULT_VIDEO_ENCODER_CONFIGS,
  STREAM_OUTPUT_ACTION,
  STREAM_OUTPUT_CODE,
  STREAM_OUTPUT_ACTION_NAMES,
  STREAM_OUTPUT_CODE_NAMES,
  DEFAULT_AUDIO_DEVICE_ID,
  SELF_AUDIO_EXCLUSION_EXES,
  isDefaultAudioDeviceId,
  parsePositivePid,
  isSelfStudioWindow,
  filterEnumeratedCaptureWindows,
  mergeCaptureWindows,
  filterEnumeratedAppAudios,
  resolveAudioDeviceForChannel,
  detectDefaultAudioChanges,
  resolveAppAudioTarget,
  normalizeEnumeratedAudioEncoders,
  normalizeVideoCodecLabel,
  resolveAudioEncoder,
  resolveVideoEncoder,
  normalizeStartStreamConfig,
  classifyStreamEvent,
  normalizeAudioOptions,
  DESKTOP_WGC_EXE_SET,
  DESKTOP_WGC_CLASS_SET,
  UWP_HOST_CLASS_SET,
  shouldCaptureGameViaWindowWgc,
  sanitizeWindowParam,
  resolveLiveWindowParam,
  computeWindowClientCrop,
  selectWindowClientCropForCapturedSize,
  normalizeClientCropFromVisualAttr,
  resolveVisualClientCropState,
  buildClientAreaWindowCreateParams,
  resolveLayerWithLiveSourceSize,
  shouldResyncDynamicVisual,
  composeLayerTransformWithClientCrop,
  parseGameTagsResponse,
  buildCreateRoomTopicParams,
  BOOST_CARD_GOAL_TIER_LEVEL,
  BOOST_CARD_CONSUME_ERROR_MESSAGES,
  buildBoostCardListQuery,
  normalizeBoostCardListResponse,
  buildConsumeBoostCardPayload,
  normalizeConsumeBoostCardResponse,
  buildAckBoostCardPayload,
  normalizeAckBoostCardResponse,
  buildBoostedUsersQuery,
  normalizeBoostedUsersResponse,
  VISUAL_FILTER_TYPE,
  buildVisualFilterPayload,
  normalizeAudioMonitorType,
  normalizeAecOption,
  buildAudioSettingParam,
  buildFavCreateParam,
  buildRecordStreamConfig,
  buildCanvasTransitionFilterPayload,
  shouldUseMediaSdkSceneTransition,
  analyzeBitmapPixels,
  IM_SDK_VERSION_CODE,
  IM_WEBCAST_SDK_VERSION,
  IM_SOCIAL_ACTION,
  IM_MEMBER_ACTION,
  createWebcastImCodec,
  collectOrderedImageUrls,
  selectPreferredImageUrl,
  isSupportedRawAvatarBuffer,
  buildImFetchUrl,
  buildImWebSocketUrl,
  buildRoomChatPayload,
  createProtoCodec,
  dispatchRpcLine,
  verifyPipeHelloLine,
  createAuthenticatedPipeServers,
  validateBrowserSourceUrl,
  isAllowedBrowserNavigationUrl,
  redactUrl,
  redactInlineUrls,
  sanitizeBrowserLayerId,
  clampBrowserSourceDimensions,
  sanitizeBrowserUserAgent,
  isSolidOpaqueWhiteBgra,
  buildSceneLayerSignature,
  BROWSER_FRAME_STALE_MAX_AGE_MS,
  browserFrameArtifactFilenames,
  isManagedBrowserFrameFile,
  deleteBrowserFrameFiles,
  cleanupStaleBrowserFrameFiles,
  normalizeConsoleMessageArgs,
  BROWSER_DEBUG_LOG_MAX_BYTES,
  BROWSER_DEBUG_LOG_KEEP_BYTES,
  truncateDebugLogBuffer,
  buildBrowserVisibilityOverrideScript,
  orderVisualIdsTopToBottom,
};
