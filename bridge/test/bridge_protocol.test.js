'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const net = require('node:net');
const os = require('node:os');
const path = require('node:path');
const {
  BLOAT_EXCLUSIONS,
  STREAM_OUTPUT_ACTION,
  STREAM_OUTPUT_CODE,
  DEFAULT_AUDIO_DEVICE_ID,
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
  resolveAudioEncoder,
  resolveVideoEncoder,
  normalizeStartStreamConfig,
  classifyStreamEvent,
  normalizeAudioOptions,
  shouldCaptureGameViaWindowWgc,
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
  browserFrameArtifactFilenames,
  isManagedBrowserFrameFile,
  deleteBrowserFrameFiles,
  cleanupStaleBrowserFrameFiles,
  normalizeConsoleMessageArgs,
  truncateDebugLogBuffer,
  buildBrowserVisibilityOverrideScript,
  orderVisualIdsTopToBottom,
} = require('../app/protocol_core.js');
const {
  extractMediasdkProto,
  resolveDefaultMainBundle,
} = require('../../scripts/extract_mediasdk_proto.js');

function findMainBundlePath() {
  const fromEnv = process.env.TTL_SOURCE_DIR && process.env.TTL_SOURCE_DIR.trim();
  if (fromEnv) {
    const direct = fromEnv.toLowerCase().endsWith('main-bundle.js')
      ? fromEnv
      : path.join(fromEnv, 'resources', 'app', 'electron', 'main-bundle.js');
    if (fs.existsSync(direct)) {
      return direct;
    }
  }
  const resolved = resolveDefaultMainBundle();
  if (resolved && fs.existsSync(resolved)) {
    return resolved;
  }
  return null;
}

function ensureProtoJsonPathOrSkip(t) {
  const protoPath = path.resolve(__dirname, '../proto/mediasdk_proto.json');
  if (fs.existsSync(protoPath)) {
    return protoPath;
  }
  const bundlePath = findMainBundlePath();
  if (!bundlePath) {
    t.skip(
      'main-bundle.js tidak ditemukan (set TTL_SOURCE_DIR atau install TikTok LIVE Studio)'
    );
    return null;
  }
  extractMediasdkProto(bundlePath, protoPath);
  return protoPath;
}

test('BLOAT_EXCLUSIONS explicitly excludes Lynx, AISDK, AR effects, static bundles, locales, and plugins', () => {
  for (const forbidden of [
    'lynx.dll',
    'aisdk',
    'libeffect',
    'static',
    'plugins',
    'live_interaction_sdk_rs_nodejs',
  ]) {
    assert.ok(BLOAT_EXCLUSIONS.includes(forbidden), `missing exclusion: ${forbidden}`);
  }
});

test('resolveAudioEncoder and resolveVideoEncoder resolve real 1.41.2 plugin names and codecParamJson', () => {
  // MediaSDK_Server.exe Layout::EnumAudioENC returns ["FAAC", "FFMEPG_AAC"], which must map to
  // MapStartStreamParam keys ["FDK_AAC", "FFMPEG_AAC"]
  const rawSdkAudioEnum = ['FAAC', 'FFMEPG_AAC'];
  assert.deepEqual(normalizeEnumeratedAudioEncoders(rawSdkAudioEnum), ['FDK_AAC', 'FFMPEG_AAC']);
  assert.deepEqual(resolveAudioEncoder(rawSdkAudioEnum, 'aac', 160), {
    codecName: 'FDK_AAC',
    bitrate: 160,
  });
  assert.deepEqual(resolveAudioEncoder(rawSdkAudioEnum, 'FFMEPG_AAC', 128), {
    codecName: 'FFMPEG_AAC',
    bitrate: 128,
  });

  const realAudioPlugins = ['FDK_AAC', 'FFMPEG_AAC'];
  assert.deepEqual(resolveAudioEncoder(realAudioPlugins, 'aac', 160), {
    codecName: 'FDK_AAC',
    bitrate: 160,
  });
  assert.deepEqual(resolveAudioEncoder(realAudioPlugins, '', 192), {
    codecName: 'FDK_AAC',
    bitrate: 192,
  });
  assert.deepEqual(resolveAudioEncoder(realAudioPlugins, 'ffmpeg_aac', 128), {
    codecName: 'FFMPEG_AAC',
    bitrate: 128,
  });

  const realVideoPlugins = [
    { name: 'ByteVC0', codec: '\u0000', hardware: false },
    { name: 'ByteVC1', codec: '\u0001', hardware: false },
    { name: 'H264_QSV_EX', codec: '\u0000', hardware: true },
    { name: 'H264_NVENC', codec: '\u0000', hardware: true },
    { name: 'H264_NVENC_EX', codec: '\u0000', hardware: true },
    { name: 'HEVC_NVENC_EX', codec: '\u0001', hardware: true },
  ];

  const autoVideo = resolveVideoEncoder(realVideoPlugins, 'auto', 6000);
  assert.equal(autoVideo.codecName, 'H264_NVENC_EX');
  assert.equal(autoVideo.codec, 'h264');
  assert.equal(autoVideo.bitrate, 6000);
  assert.equal(autoVideo.hardware, true);
  assert.deepEqual(JSON.parse(autoVideo.codecParamJson), {
    b_frames: 0,
    key_sec: 1,
    preset: 'p2',
    rate_control: 'CBR',
    lookahead: 0,
    temporal_aq: false,
  });

  const hevcVideo = resolveVideoEncoder(realVideoPlugins, 'hevc', 5000);
  assert.equal(hevcVideo.codecName, 'HEVC_NVENC_EX');
  assert.equal(JSON.parse(hevcVideo.codecParamJson).temporal_aq, false);

  const softVideo = resolveVideoEncoder(realVideoPlugins, 'software', 4000);
  assert.equal(softVideo.codecName, 'ByteVC0');
  assert.equal(JSON.parse(softVideo.codecParamJson).preset, 'superfast');

  // Disabled H264_QSV_EX is skipped when resolving QSV fallback
  const qsvFallback = resolveVideoEncoder(
    [{ name: 'H264_QSV_EX', codec: 'h264', hardware: true }, { name: 'ByteVC0', codec: 'h264', hardware: false }],
    'auto',
    3500
  );
  assert.equal(qsvFallback.codecName, 'ByteVC0');
});

test('normalizeStartStreamConfig and ls_rtmp.StartStream round-trip VideoCodec, AudioCodec, audioTrack=1, and SEI', (t) => {
  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);

  const resolvedAudio = resolveAudioEncoder(['FDK_AAC', 'FFMPEG_AAC'], 'aac', 160);
  const resolvedVideo = resolveVideoEncoder(
    [{ name: 'H264_NVENC_EX', codec: 'h264', hardware: true }],
    '',
    6000
  );

  const normalized = normalizeStartStreamConfig(
    {
      roomId: '7717347040850955015',
      width: 1080,
      height: 1920,
      fps: 60,
      isPortrait: true,
      isGameTopic: false,
      streamConfig: {
        streamId: '2138196182345711700',
        streamInfo: {
          url: 'rtmpq://push-rtmp-f5-sg01.tiktokcdn.com/game',
          key: 'stream-2138196182345711700',
          reconnectCount: 1,
          reconnectTime: 5,
          type: 7,
          cdnIps: '203.0.113.1',
          plainText: '{"uid":"1","roomId":"7717347040850955015","aid":8311,"timestamp":"1700000000"}',
          delay: 0,
          vpaasConfig: '{}',
        },
        videoCodec: { bitrate: 6000 },
        audioCodec: { codecName: 'aac', bitrate: 160 },
        strategy: { strategy: 1, minBitrate: 3000 },
        audioTrack: 0, // Legacy broken 0 must be upgraded to 1 (AUDIO_TRACK_0)
        fallbackStreamInfo: null,
      },
    },
    resolvedVideo,
    resolvedAudio
  );

  assert.equal(normalized.audioTrack, 1);
  assert.equal(normalized.videoModelId, 0);
  assert.equal(normalized.codecId, 'VIDEO_CODEC_ID_0');
  assert.equal(normalized.flvMetadataOrientation, 'vertical');
  assert.equal(normalized.topicType, 0);
  assert.equal(normalized.audioCodec.codecName, 'FDK_AAC');
  assert.equal(normalized.videoCodec.codecName, 'H264_NVENC_EX');
  assert.equal(normalized.strategy.strategy, 2); // ABR_SENSITIVE
  assert.equal(normalized.strategy.minBitrate, 1800); // 30% of 6000 kbps
  assert.equal(normalized.fallbackStreamInfo, undefined);
  assert.equal(normalized.streamInfo.cipher, '7717347040850955015');

  const startEnv = codec.encodeRpcCall('ls_rtmp.StartStream', 'call_99', {
    streams: [normalized],
    reason: 0,
  });
  assert.ok(Buffer.isBuffer(startEnv.requestHeader));
  assert.ok(startEnv.serializedData.length > 40);

  const StartReqType = codec.root.lookupType('ls_rtmp.StartStream.Request');
  const decodedStart = StartReqType.decode(startEnv.serializedData);
  assert.equal(decodedStart.streams.length, 1);
  const wireStream = decodedStart.streams[0];
  assert.equal(wireStream.streamId, '2138196182345711700');
  assert.equal(wireStream.audioTrack, 1);
  assert.equal(wireStream.codecId, 'VIDEO_CODEC_ID_0');
  assert.equal(wireStream.flvMetadataOrientation, 'vertical');
  assert.equal(wireStream.topicType, 0);
  assert.equal(wireStream.videoCodec.codecName, 'H264_NVENC_EX');
  assert.equal(wireStream.videoCodec.bitrate, 6000);
  assert.ok(wireStream.videoCodec.codecParamJson.includes('"preset":"p2"'));
  assert.ok(wireStream.videoCodec.codecParamJson.includes('"lookahead":0'));
  assert.ok(wireStream.videoCodec.codecParamJson.includes('"key_sec":1'));
  assert.equal(wireStream.audioCodec.codecName, 'FDK_AAC');
  assert.equal(wireStream.audioCodec.bitrate, 160);
  assert.equal(Object.prototype.hasOwnProperty.call(wireStream, 'fallbackStreamInfo'), false);

  const roomEnv = codec.encodeRpcCall('ls_rtmp.SetStreamRoomID', 'call_room', {
    roomId: '7717347040850955015',
  });
  assert.ok(roomEnv.serializedData.length > 4);

  const seiEnv = codec.encodeRpcCall('ls_rtmp.SetMultipleIFrameSEI', 'call_sei', {
    seiInfos: [
      {
        videoModelId: 0,
        flushImmediately: true,
        seiOpt: 1,
        seiType: 1,
        key: 'ttls_live_scene',
        sei: 'live_studio',
      },
    ],
  });
  const SeiReqType = codec.root.lookupType('ls_rtmp.SetMultipleIFrameSEI.Request');
  const decodedSei = SeiReqType.decode(seiEnv.serializedData);
  assert.equal(decodedSei.seiInfos[0].key, 'ttls_live_scene');
  assert.equal(decodedSei.seiInfos[0].sei, 'live_studio');

  const reconfigEnv = codec.encodeRpcCall('ls_videoqualitymanager.ReconfigVideoOutput', 'call_100', {
    streamId: 'str_101',
    width: 1280,
    height: 720,
    fps: 30,
    reason: 'perf',
    abrStrategy: '{"up":2500,"down":1250}',
  });
  assert.ok(reconfigEnv.serializedData.length > 10);
});

test('OnStreamEvent decodes and classifyStreamEvent distinguishes connected, fallback, and fatal encoder/stream errors', (t) => {
  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);
  const StreamEvtType = codec.root.lookupType('ls_state.Callback.RTMP.OnStreamEvent');

  const connectedBuf = Buffer.from(
    StreamEvtType.encode(
      StreamEvtType.create({
        streamId: '2138196182345711700',
        action: STREAM_OUTPUT_ACTION.OUTPUT_ACTION_CONNECTED,
        code: STREAM_OUTPUT_CODE.OUTPUT_SUCCESS,
        extra: '',
        timeEpoch: 1700000000,
        curType: 7,
        fallbackType: 0,
      })
    ).finish()
  );
  const decodedConnected = codec.decodeEventPayload(
    'ls_state.Callback.RTMP.OnStreamEvent',
    connectedBuf
  );
  assert.equal(decodedConnected.streamId, '2138196182345711700');
  const clsOk = classifyStreamEvent(decodedConnected);
  assert.equal(clsOk.status, 'connected');
  assert.equal(clsOk.isFatal, false);

  const errCode3Buf = Buffer.from(
    StreamEvtType.encode(
      StreamEvtType.create({
        streamId: '2138196182345711700',
        action: STREAM_OUTPUT_ACTION.OUTPUT_ACTION_DISCONNECTED,
        code: STREAM_OUTPUT_CODE.OUTPUT_INVALID_STREAM,
        extra: 'Failed to create audio encoder',
        timeEpoch: 1700000001,
        curType: 7,
        fallbackType: 0,
      })
    ).finish()
  );
  const decodedErr3 = codec.decodeEventPayload('ls_state.Callback.RTMP.OnStreamEvent', errCode3Buf);
  const clsErr3 = classifyStreamEvent(decodedErr3);
  assert.equal(clsErr3.status, 'error');
  assert.equal(clsErr3.isFatal, true);
  assert.match(clsErr3.errorMessage, /OUTPUT_INVALID_STREAM/);

  const encodeFailCls = classifyStreamEvent({
    streamId: '2138196182345711700',
    action: STREAM_OUTPUT_ACTION.OUTPUT_ACTION_ENCODE_FAILED,
    code: STREAM_OUTPUT_CODE.OUTPUT_INVALID_AUDIO_CODEC,
    extra: 'audio encoder source failed',
  });
  assert.equal(encodeFailCls.status, 'error');
  assert.equal(encodeFailCls.isFatal, true);
  assert.match(encodeFailCls.errorMessage, /OUTPUT_INVALID_AUDIO_CODEC/);

  const fallbackCls = classifyStreamEvent({
    streamId: '2138196182345711700',
    action: STREAM_OUTPUT_ACTION.OUTPUT_ACTION_FALLBACK,
    code: STREAM_OUTPUT_CODE.OUTPUT_CONNECT_FAILED,
    curType: 7,
    fallbackType: 1,
  });
  assert.equal(fallbackCls.status, 'reconnecting');
  assert.equal(fallbackCls.isFatal, false);
});

test('Lyrax microphone vs non-Lyrax speaker loopback SetAudioUniAttr omits proto3_optional ANS/AGC on non-Lyrax', (t) => {
  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);
  const SetAttrReq = codec.root.lookupType('ls_audio.SetAudioUniAttr.Request');

  const normOpts = normalizeAudioOptions(4, 0);
  assert.deepEqual(normOpts, { ansOption: 5, agcOption: 0 });

  const micEnv = codec.encodeRpcCall('ls_audio.SetAudioUniAttr', 'call_mic', {
    audioId: 'aud_mic',
    audioUniAttr: {
      settingParam: { volume: 1.0, mute: false, syncOffset: 0, downMixMono: false },
      ansOption: normOpts.ansOption,
      agcOption: normOpts.agcOption,
    },
  });
  const decodedMic = SetAttrReq.decode(micEnv.serializedData);
  assert.equal(Object.prototype.hasOwnProperty.call(decodedMic.audioUniAttr, 'ansOption'), true);
  assert.equal(Object.prototype.hasOwnProperty.call(decodedMic.audioUniAttr, 'agcOption'), true);

  const spkEnv = codec.encodeRpcCall('ls_audio.SetAudioUniAttr', 'call_spk', {
    audioId: 'aud_spk',
    audioUniAttr: {
      settingParam: { volume: 1.0, mute: false, syncOffset: 0, downMixMono: false },
    },
  });
  const decodedSpk = SetAttrReq.decode(spkEnv.serializedData);
  assert.equal(Object.prototype.hasOwnProperty.call(decodedSpk.audioUniAttr, 'ansOption'), false);
  assert.equal(Object.prototype.hasOwnProperty.call(decodedSpk.audioUniAttr, 'agcOption'), false);

  const PeakType = codec.root.lookupType('ls_state.Callback.Audio.OnAudioPeakEvent');
  const peakBuf = Buffer.from(
    PeakType.encode(
      PeakType.create({
        info: [{ audioId: 'aud_mic', peak: [0.25, 0.5], devicePeak: [0.25, 0.5], isTrack: false }],
      })
    ).finish()
  );
  const decodedPeak = codec.decodeEventPayload('ls_state.Callback.Audio.OnAudioPeakEvent', peakBuf);
  assert.equal(decodedPeak.info.length, 1);
  assert.equal(decodedPeak.info[0].audioId, 'aud_mic');
});

test('dispatchRpcLine routes valid JSON-RPC calls and returns structured error on malformed JSON or unknown method', async () => {
  const handlers = {
    'bridge.ping': async () => ({ pong: true, aid: 8311 }),
  };

  const okResp = JSON.parse(
    await dispatchRpcLine('{"id":7,"method":"bridge.ping","params":{}}', handlers)
  );
  assert.deepEqual(okResp, {
    id: 7,
    ok: true,
    result: { pong: true, aid: 8311 },
    error: null,
  });

  const unknownResp = JSON.parse(
    await dispatchRpcLine('{"id":8,"method":"unknown.op","params":{}}', handlers)
  );
  assert.equal(unknownResp.id, 8);
  assert.equal(unknownResp.ok, false);
  assert.match(unknownResp.error, /Unknown RPC method/);

  const badJsonResp = JSON.parse(await dispatchRpcLine('{broken-json', handlers));
  assert.equal(badJsonResp.ok, false);
  assert.match(badJsonResp.error, /Invalid JSON/);
});

test('shouldCaptureGameViaWindowWgc routes Electron, WebView2, browsers, and forbidGameInject to WGC while preserving real games', () => {
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'Game',
      payload: { executeName: 'msedgewebview2.exe', className: 'Chrome_WidgetWin_1' },
    }),
    true
  );
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'game',
      payload: { executeName: 'C:\\Users\\App\\Antigravity.exe', className: 'Chrome_WidgetWin_1' },
    }),
    true
  );
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'game',
      payload: { executeName: 'Discord.exe', className: 'Chrome_WidgetWin_1' },
    }),
    true
  );
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'game',
      forbidGameInject: true,
      payload: { executeName: 'VALORANT-Win64-Shipping.exe', className: 'UnrealWindow' },
    }),
    true
  );
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'game',
      forbidGameInject: false,
      payload: { executeName: 'VALORANT-Win64-Shipping.exe', className: 'UnrealWindow' },
    }),
    false
  );
});

test('resolveLiveWindowParam preserves exact live HWND and re-resolves stale HWNDs across app restarts', () => {
  const liveWindows = [
    {
      hwnd: '991122',
      pid: '4100',
      className: 'Chrome_WidgetWin_1',
      executeName: 'msedgewebview2.exe',
      titleName: '(61) WhatsApp',
      windowSize: { x: 1920, y: 1021 },
    },
    {
      hwnd: '6162614',
      pid: '2420',
      className: 'Chrome_WidgetWin_1',
      executeName: 'Antigravity.exe',
      titleName: 'tiktok-studio-lite - Antigravity',
      windowSize: { x: 1920, y: 1032 },
    },
  ];

  const exact = resolveLiveWindowParam(
    {
      hwnd: '6162614',
      pid: '2420',
      className: 'Chrome_WidgetWin_1',
      executeName: 'Antigravity.exe',
      titleName: 'Old Title',
    },
    liveWindows
  );
  assert.equal(exact.matchedLive, true);
  assert.equal(exact.reResolved, false);
  assert.equal(String(exact.windowParam.hwnd), '6162614');

  const stale = resolveLiveWindowParam(
    {
      hwnd: '592432',
      pid: '18880',
      className: 'Chrome_WidgetWin_1',
      executeName: 'msedgewebview2.exe',
      titleName: '(57) WhatsApp',
    },
    liveWindows
  );
  assert.equal(stale.matchedLive, true);
  assert.equal(stale.reResolved, true);
  assert.equal(String(stale.windowParam.hwnd), '991122');
  assert.equal(String(stale.windowParam.pid), '4100');
});

test('analyzeBitmapPixels rejects pure-black or sub-640px frames and approves real desktop BGRA frames', () => {
  const black1080 = Buffer.alloc(1920 * 1080 * 4, 0);
  for (let i = 3; i < black1080.length; i += 4) {
    black1080[i] = 255;
  }
  const blackStats = analyzeBitmapPixels(black1080, 1920, 1080);
  assert.equal(blackStats.ok, false);
  assert.equal(blackStats.nonBlackRatio, 0);
  assert.equal(blackStats.meanLuma, 0);

  const tinyNonBlack = Buffer.alloc(320 * 180 * 4, 180);
  const tinyStats = analyzeBitmapPixels(tinyNonBlack, 320, 180);
  assert.equal(tinyStats.ok, false);
  assert.ok(tinyStats.nonBlackRatio > 0.9);

  const hdDesktop = Buffer.alloc(1280 * 720 * 4);
  for (let i = 0; i < hdDesktop.length; i += 4) {
    hdDesktop[i] = 48; // B
    hdDesktop[i + 1] = 96; // G
    hdDesktop[i + 2] = 64; // R
    hdDesktop[i + 3] = 255; // A
  }
  const hdStats = analyzeBitmapPixels(hdDesktop, 1280, 720);
  assert.equal(hdStats.ok, true);
  assert.equal(hdStats.width, 1280);
  assert.equal(hdStats.height, 720);
  assert.equal(hdStats.nonBlackRatio, 1);
  assert.ok(hdStats.meanLuma > 80);
});

test('UpdateCanvasLayout, SetMixParameter BT709, and CreateSnapshot / OnSnapshotCompleted round-trip cleanly', (t) => {
  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);

  const layoutEnv = codec.encodeRpcCall('ls_layout.UpdateCanvasLayout', 'call_layout', {
    canvasInfo: {
      sceneInfo: { layoutMode: 0, sceneId: 'obs_scene_main' },
      canvasId: '72057594926370583',
    },
    viewRect: { left: 0, top: 0, width: 1920, height: 1080 },
    layoutViewRect: { left: 0, top: 0, width: 1920, height: 1080 },
    outputSize: { x: 1920, y: 1080 },
  });
  const LayoutReq = codec.root.lookupType('ls_layout.UpdateCanvasLayout.Request');
  const decodedLayout = LayoutReq.decode(layoutEnv.serializedData);
  assert.equal(decodedLayout.canvasInfo.canvasId, '72057594926370583');
  assert.equal(decodedLayout.layoutViewRect.width, 1920);
  assert.equal(decodedLayout.layoutViewRect.height, 1080);
  assert.equal(decodedLayout.outputSize.x, 1920);
  assert.equal(decodedLayout.outputSize.y, 1080);

  const mixEnv = codec.encodeRpcCall('ls_layout.SetMixParameter', 'call_mix', {
    videoModelId: 0,
    videoMix: {
      outputSize: { x: 1920, y: 1080 },
      colorConfig: { colorRange: 1, colorSpace: 1 },
      fps: 60,
      pixelFormat: 3,
      focusNv12: false,
    },
  });
  const MixReq = codec.root.lookupType('ls_layout.SetMixParameter.Request');
  const decodedMix = MixReq.decode(mixEnv.serializedData);
  assert.equal(decodedMix.videoMix.colorConfig.colorRange, 1);
  assert.equal(decodedMix.videoMix.colorConfig.colorSpace, 1);

  const snapEnv = codec.encodeRpcCall('ls_snapshot.CreateSnapshot', 'call_snap', {
    requestId: 'snap_1',
    targetType: 2,
    targetId: '72057594926370583',
    filterStage: 2,
    outputFilePath: 'C:\\temp\\verify.png',
    format: 2,
    outputWidth: 1920,
    outputHeight: 1080,
    jpegQuality: 92,
    timeoutMs: 2500,
    notifyFrameCaptured: false,
  });
  const SnapReq = codec.root.lookupType('ls_snapshot.CreateSnapshot.Request');
  const decodedSnapReq = SnapReq.decode(snapEnv.serializedData);
  assert.equal(decodedSnapReq.requestId, 'snap_1');
  assert.equal(decodedSnapReq.targetType, 2);
  assert.equal(decodedSnapReq.format, 2);
  assert.equal(decodedSnapReq.outputWidth, 1920);
  assert.equal(decodedSnapReq.outputHeight, 1080);

  const SnapEvt = codec.root.lookupType('ls_state.Callback.Snapshot.OnSnapshotCompleted');
  const evtBuf = Buffer.from(
    SnapEvt.encode(
      SnapEvt.create({
        requestId: 'snap_1',
        snapshotId: 'sdk_snap_42',
        result: 1,
        errorCode: 0,
        failedStage: 0,
        outputFilePath: 'C:\\temp\\verify.png',
        width: 1920,
        height: 1080,
        format: 2,
        fileSize: 451234,
      })
    ).finish()
  );
  const decodedSnapEvt = codec.decodeEventPayload(
    'ls_state.Callback.Snapshot.OnSnapshotCompleted',
    evtBuf
  );
  assert.equal(decodedSnapEvt.requestId, 'snap_1');
  assert.equal(decodedSnapEvt.result, 1);
  assert.equal(decodedSnapEvt.width, 1920);
  assert.equal(decodedSnapEvt.height, 1080);
});

test('resolveAudioDeviceForChannel resolves "default" mic and speaker to live system defaults and preserves explicit devices', () => {
  assert.equal(DEFAULT_AUDIO_DEVICE_ID, 'default');
  assert.equal(isDefaultAudioDeviceId('default'), true);
  assert.equal(isDefaultAudioDeviceId(' DEFAULT '), true);
  assert.equal(isDefaultAudioDeviceId('{0.0.0.00000000}.{abc}'), false);

  const liveAudio = {
    defaultInput: {
      id: '{0.0.1.00000000}.{mic-def}',
      name: 'Voicemeeter Out B1',
      deviceTransportType: '',
    },
    defaultOutput: {
      id: '{0.0.0.00000000}.{spk-def}',
      name: 'Voicemeeter Input',
      deviceTransportType: '',
    },
    microphones: [
      { id: '{0.0.1.00000000}.{mic-1}', name: 'Other Mic' },
      { id: '{0.0.1.00000000}.{mic-def}', name: 'Voicemeeter Out B1' },
    ],
    speakers: [
      { id: '{0.0.0.00000000}.{cable-in}', name: 'CABLE In 16ch' },
      { id: '{0.0.0.00000000}.{spk-def}', name: 'Voicemeeter Input' },
    ],
  };

  // Default speaker must resolve to system defaultOutput, NOT speakers[0] (CABLE In 16ch)
  const defSpk = resolveAudioDeviceForChannel(
    { id: 'aud_spk_1', kind: 'speaker', device: { id: 'default', name: 'Default' } },
    liveAudio
  );
  assert.equal(defSpk.resolved, true);
  assert.equal(defSpk.usesDefault, true);
  assert.equal(defSpk.deviceId, '{0.0.0.00000000}.{spk-def}');
  assert.equal(defSpk.device.name, 'Voicemeeter Input');

  const defMic = resolveAudioDeviceForChannel(
    { id: 'aud_mic_1', kind: 'mic', device: { id: 'default', name: 'Default' } },
    liveAudio
  );
  assert.equal(defMic.resolved, true);
  assert.equal(defMic.usesDefault, true);
  assert.equal(defMic.deviceId, '{0.0.1.00000000}.{mic-def}');
  assert.equal(defMic.device.name, 'Voicemeeter Out B1');

  // Explicit user-chosen device stays pinned and gets enriched live name
  const explicit = resolveAudioDeviceForChannel(
    { id: 'aud_spk_2', kind: 'speaker', device: { id: '{0.0.0.00000000}.{cable-in}', name: '' } },
    liveAudio
  );
  assert.equal(explicit.resolved, true);
  assert.equal(explicit.usesDefault, false);
  assert.equal(explicit.deviceId, '{0.0.0.00000000}.{cable-in}');
  assert.equal(explicit.device.name, 'CABLE In 16ch');

  // Fallback to first enumerated device only when default endpoint is unavailable
  const fallbackSpk = resolveAudioDeviceForChannel(
    { id: 'aud_spk_3', kind: 'speaker', device: { id: 'default' } },
    { defaultOutput: null, speakers: liveAudio.speakers }
  );
  assert.equal(fallbackSpk.resolved, true);
  assert.equal(fallbackSpk.deviceId, '{0.0.0.00000000}.{cable-in}');
});

test('filterEnumeratedAppAudios and resolveAppAudioTarget re-resolve live PIDs across game restarts and round-trip CreateAPPAudio', (t) => {
  assert.equal(parsePositivePid('5792'), 5792);
  assert.equal(parsePositivePid('5792_app_output'), 5792);
  assert.equal(parsePositivePid(0), 0);
  assert.equal(parsePositivePid('default'), 0);

  const filtered = filterEnumeratedAppAudios([
    { id: '100', name: 'MediaSDK_Server.exe', exe: 'C:\\app\\MediaSDK_Server.exe' },
    { id: '101', name: 'TikTok LIVE Studio.exe', exe: 'C:\\app\\TikTok LIVE Studio.exe' },
    { id: '102', name: 'tiktok-studio-lite.exe', exe: 'C:\\app\\tiktok-studio-lite.exe' },
    { id: '4200', name: 'javaw.exe', exe: '\\Device\\HarddiskVolume3\\Program Files\\Java\\bin\\javaw.exe' },
    { id: '5792', name: 'Discord.exe', exe: '\\Device\\HarddiskVolume3\\Discord\\Discord.exe' },
  ]);
  assert.equal(filtered.length, 2);
  assert.deepEqual(
    filtered.map((a) => a.id),
    ['4200', '5792']
  );

  // Restarted Minecraft: saved pid 1111 is stale, live EnumAppAudio has javaw.exe at pid 4200
  const reResolved = resolveAppAudioTarget(
    {
      id: 'aud_app_mc',
      kind: 'app',
      name: 'Minecraft Audio',
      target: { pid: 1111, exeName: 'javaw.exe', windowTitle: 'Minecraft 1.21.4' },
    },
    {
      appAudios: filtered,
      windows: [
        { pid: '4200', executeName: 'javaw.exe', titleName: 'Minecraft 1.21.4' },
      ],
      games: [],
      isPidAlive: (pid) => pid === 4200,
    }
  );
  assert.equal(reResolved.resolved, true);
  assert.equal(reResolved.pid, '4200');
  assert.equal(reResolved.device.id, '4200');
  assert.equal(reResolved.reResolved, true);
  assert.equal(reResolved.matchedVia, 'appAudioExe');

  // Game running before it has opened an audio session yet -> resolves from live games/windows list
  const silentGame = resolveAppAudioTarget(
    {
      id: 'aud_app_bedrock',
      kind: 'app',
      name: 'Minecraft Bedrock Audio',
      target: { pid: 0, exeName: 'Minecraft.Windows.exe', windowTitle: 'Minecraft' },
    },
    {
      appAudios: filtered,
      windows: [],
      games: [{ pid: '8820', executeName: 'Minecraft.Windows.exe', titleName: 'Minecraft' }],
      isPidAlive: (pid) => pid === 8820,
    }
  );
  assert.equal(silentGame.resolved, true);
  assert.equal(silentGame.pid, '8820');
  assert.equal(silentGame.matchedVia, 'windowExe');

  // Dead PID with no live exe match -> unresolved
  const dead = resolveAppAudioTarget(
    {
      id: 'aud_app_gone',
      kind: 'app',
      name: 'Closed Game',
      target: { pid: 7777, exeName: 'closedgame.exe', windowTitle: '' },
    },
    {
      appAudios: filtered,
      windows: [],
      games: [],
      isPidAlive: () => false,
    }
  );
  assert.equal(dead.resolved, false);

  // Proto round-trip for ls_audio.CreateAPPAudio and ls_audio.SystemSupportAppAudio
  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);
  const appReqEnv = codec.encodeRpcCall('ls_audio.CreateAPPAudio', 'call_app_1', {
    audioUniAttr: {
      type: 2,
      audioTrack: 1,
      device: reResolved.device,
      settingParam: { volume: 1.0, mute: false, syncOffset: 0, downMixMono: false },
      captureParam: {},
    },
    excludePid: false,
  });
  const CreateAppReq = codec.root.lookupType('ls_audio.CreateAPPAudio.Request');
  const decodedAppReq = CreateAppReq.decode(appReqEnv.serializedData);
  assert.equal(decodedAppReq.audioUniAttr.type, 2);
  assert.equal(decodedAppReq.audioUniAttr.audioTrack, 1);
  assert.equal(decodedAppReq.audioUniAttr.device.id, '4200');
  assert.equal(decodedAppReq.excludePid, false);

  const SupportResp = codec.root.lookupType('ls_audio.SystemSupportAppAudio.Response');
  const supportBuf = Buffer.from(SupportResp.encode(SupportResp.create({ support: true })).finish());
  const decodedSupport = codec.decodeResponsePayload('ls_audio.SystemSupportAppAudio', supportBuf);
  assert.equal(decodedSupport.support, true);
});

test('client-area window capture routes Minecraft Java/Bedrock to game hook, computes DWM client insets, and composes Fit/Fill crops', (t) => {
  // Minecraft Java (OpenGL via javaw.exe) & Bedrock (UWP Minecraft.Windows.exe) stay on ls_game hook first
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'game',
      payload: { executeName: 'javaw.exe', className: 'GLFW30' },
    }),
    false
  );
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'game',
      payload: { executeName: 'Minecraft.Windows.exe', className: 'ApplicationFrameWindow' },
    }),
    false
  );
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'game',
      payload: { executeName: 'Minecraft.Windows.exe', className: 'Windows.UI.Core.CoreWindow' },
    }),
    false
  );
  // Generic ApplicationFrameHost desktop apps still route to WGC
  assert.equal(
    shouldCaptureGameViaWindowWgc({
      kind: 'game',
      payload: { executeName: 'ApplicationFrameHost.exe', className: 'ApplicationFrameWindow' },
    }),
    true
  );

  // DWM extended frame bounds (986x693) vs client screen rect (984x661) -> exact [1, 31, 1, 1] crop
  const dwmCrop = computeWindowClientCrop(
    { left: 107, top: 80, right: 1093, bottom: 773 },
    { left: 108, top: 111, right: 1092, bottom: 772 },
    false
  );
  assert.deepEqual(dwmCrop, {
    valid: true,
    frameWidth: 986,
    frameHeight: 693,
    clientWidth: 984,
    clientHeight: 661,
    insetLeft: 1,
    insetTop: 31,
    insetRight: 1,
    insetBottom: 1,
  });

  const winCrop = computeWindowClientCrop(
    { left: 100, top: 80, right: 1100, bottom: 780 },
    { left: 108, top: 111, right: 1092, bottom: 772 },
    false
  );
  assert.equal(winCrop.insetLeft, 8);
  assert.equal(winCrop.insetTop, 31);
  assert.equal(winCrop.clientWidth, 984);
  assert.equal(winCrop.clientHeight, 661);

  // Prevent double-cropping if capture backend already delivered a 984x661 client-only frame
  const alreadyClient = selectWindowClientCropForCapturedSize(dwmCrop, winCrop, 984, 661);
  assert.equal(alreadyClient.insetTop, 0);
  assert.equal(alreadyClient.clientWidth, 984);
  assert.equal(alreadyClient.clientHeight, 661);

  // When WGC delivers 986x693 DWM frame, select dwmCrop; when 1000x700 WinRect, select winCrop
  assert.equal(selectWindowClientCropForCapturedSize(dwmCrop, winCrop, 986, 693).insetLeft, 1);
  assert.equal(selectWindowClientCropForCapturedSize(dwmCrop, winCrop, 1000, 700).insetLeft, 8);

  // normalizeClientCropFromVisualAttr parses MediaSDK ApplyGameWindowClientClip output
  const fromAttr = normalizeClientCropFromVisualAttr({
    size: { x: 986, y: 693 },
    transform: { clip: { x: 1, y: 31, z: 1, w: 1 } },
  });
  assert.equal(fromAttr.valid, true);
  assert.equal(fromAttr.clientWidth, 984);
  assert.equal(fromAttr.clientHeight, 661);

  // Compose client insets + Fill symmetric vertical crop (53.75px top/bottom on 984x661 client area)
  const fillAttr = composeLayerTransformWithClientCrop(
    {
      kind: 'window',
      x: 0,
      y: 0,
      width: 1920,
      height: 1080,
      sourceWidth: 984,
      sourceHeight: 661,
      cropLeft: 0,
      cropTop: 53.75,
      cropRight: 0,
      cropBottom: 53.75,
      visible: true,
    },
    1920,
    1080,
    60,
    2,
    dwmCrop
  );
  assert.deepEqual(fillAttr.size, { x: 986, y: 693 });
  assert.deepEqual(fillAttr.transform.clip, { x: 1, y: 84.75, z: 1, w: 54.75 });
  assert.ok(Math.abs(fillAttr.transform.scale.x - 1920 / 984) < 1e-6);
  assert.ok(Math.abs(fillAttr.transform.scale.y - 1080 / 553.5) < 1e-6);

  // Client-area window create params round-trip through ls_game.Create (forbidGameInject=true)
  const params = buildClientAreaWindowCreateParams(
    { hwnd: '1640724', pid: '21832', executeName: 'Notepad.exe', titleName: 'Untitled' },
    { showCursor: false, forceWinrt: true, fps: 60 }
  );
  assert.equal(params.gameClientWindowParam.forbidGameInject, true);
  assert.equal(params.gameClientWindowParam.implVersion, 2);
  assert.equal(params.windowParam.compatiable, false);

  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);
  const gameEnv = codec.encodeRpcCall('ls_game.Create', 'call_game_client', {
    visualUniAttr: fillAttr,
    createParam: params.gameClientWindowParam,
  });
  const GameCreateReq = codec.root.lookupType('ls_game.Create.Request');
  const decodedGame = GameCreateReq.decode(gameEnv.serializedData);
  assert.equal(decodedGame.createParam.forbidGameInject, true);
  assert.equal(decodedGame.createParam.implVersion, 2);
  assert.equal(decodedGame.visualUniAttr.transform.clip.y, 84.75);
});

test('parseGameTagsResponse and buildCreateRoomTopicParams match 1.41.2 hashtag list and room/create topic rules', () => {
  const parsed = parseGameTagsResponse({
    status_code: 0,
    data: {
      live_studio_hashtag: [{ id: 5, title: 'Gaming' }],
      game_tag_list: [
        { id: 105, show_name: 'Minecraft', full_name: 'Minecraft', short_name: 'MC' },
        { id: 105, show_name: 'Minecraft Duplicate' }, // dedupe by id
        { id: 0, show_name: 'Invalid Zero' },
        { id: 110, full_name: 'Roblox' },
        { id: 106, show_name: 'Mobile Legends: Bang Bang' },
        { id: 999, show_name: '   ' },
      ],
    },
  });
  assert.deepEqual(parsed, {
    tags: [
      { id: '105', name: 'Minecraft' },
      { id: '110', name: 'Roblox' },
      { id: '106', name: 'Mobile Legends: Bang Bang' },
    ],
  });

  // Gaming topic with selected Minecraft tag (even if prior createInfo had a non-gaming hashtag)
  assert.deepEqual(
    buildCreateRoomTopicParams(
      { isGameTopic: true, hashtagId: 5, gameTagId: '105' },
      { hashtag: { id: 1 }, game_tag: { id: 0 } }
    ),
    { hashtagId: '5', gameTagId: '105' }
  );

  // Explicit gameTagId without hashtagId forces hashtag 5 (Gaming)
  assert.deepEqual(
    buildCreateRoomTopicParams({ gameTagId: '105' }, { hashtag: { id: 1 } }),
    { hashtagId: '5', gameTagId: '105' }
  );

  // Gaming topic without chosen game tag falls back to Other Game (-1) when createInfo has no game_tag
  assert.deepEqual(
    buildCreateRoomTopicParams({ isGameTopic: true }, {}),
    { hashtagId: '5', gameTagId: '-1' }
  );

  // Non-gaming topic clears both hashtagId and gameTagId
  assert.deepEqual(
    buildCreateRoomTopicParams({ isGameTopic: false, gameTagId: '105' }, { hashtag: { id: 5 }, game_tag: { id: 105 } }),
    { hashtagId: '0', gameTagId: '0' }
  );
});

test('resolveVisualClientCropState stays idempotent across repeated syncs with Fill/user crop on window and game-hook layers', () => {
  const dwmWin32Crop = computeWindowClientCrop(
    { left: 107, top: 80, right: 1093, bottom: 773 },
    { left: 108, top: 111, right: 1092, bottom: 772 },
    false
  );
  assert.equal(dwmWin32Crop.clientWidth, 984);
  assert.equal(dwmWin32Crop.clientHeight, 661);

  const fillLayer = {
    x: 0,
    y: 0,
    width: 1920,
    height: 1080,
    sourceWidth: 984,
    sourceHeight: 661,
    cropLeft: 0,
    cropTop: 53.75,
    cropRight: 0,
    cropBottom: 53.75,
  };

  // --- 1. Client-area WGC window layer: Sync 1 -> Fill -> Sync 2 -> Sync 3 ---
  // Sync 1 (untouched visual before first SetVisualUniAttr, not yet ready)
  const wSync1Probe = resolveVisualClientCropState({
    backend: 'ls_game_client_wgc',
    customUniAttrApplied: false,
    isVisualReady: false,
    visualAttr: { size: { x: 984, y: 661 }, transform: { clip: { x: 0, y: 0, z: 0, w: 0 } } },
    windowSize: { x: 984, y: 661 },
    hwnd: '19007500',
  });
  assert.equal(wSync1Probe.needsWin32Query, true);
  assert.equal(wSync1Probe.capturedWidth, 0);
  assert.equal(wSync1Probe.capturedHeight, 0);

  const wSync1 = resolveVisualClientCropState({
    backend: 'ls_game_client_wgc',
    customUniAttrApplied: false,
    isVisualReady: false,
    visualAttr: { size: { x: 984, y: 661 }, transform: { clip: { x: 0, y: 0, z: 0, w: 0 } } },
    windowSize: { x: 984, y: 661 },
    hwnd: '19007500',
    win32Crop: dwmWin32Crop,
    win32Queried: true,
  });
  assert.equal(wSync1.sourceWidth, 984);
  assert.equal(wSync1.sourceHeight, 661);
  assert.deepEqual(
    [
      wSync1.clientCrop.insetLeft,
      wSync1.clientCrop.insetTop,
      wSync1.clientCrop.insetRight,
      wSync1.clientCrop.insetBottom,
    ],
    [1, 31, 1, 1]
  );

  // Apply Fill SetVisualUniAttr -> MediaSDK now stores OUR composed clip [1, 84.75, 1, 54.75]
  const appliedFillAttr = composeLayerTransformWithClientCrop(
    fillLayer,
    1920,
    1080,
    60,
    2,
    wSync1.clientCrop
  );
  assert.deepEqual(appliedFillAttr.transform.clip, { x: 1, y: 84.75, z: 1, w: 54.75 });

  // Sync 2 & Sync 3 (both while !isVisualReady and once isVisualReady=true): GetVisualUniAttr
  // returns OUR composed clip [1, 84.75, 1, 54.75], yet clientCrop & sourceHeight must NOT shrink.
  let prevCrop = wSync1.clientCrop;
  let prevKey = wSync1.frameKey;
  for (const readyState of [false, true, true]) {
    let next = resolveVisualClientCropState({
      backend: 'ls_game_client_wgc',
      customUniAttrApplied: true,
      isVisualReady: readyState,
      visualAttr: appliedFillAttr,
      eventReadySize: readyState ? { x: 986, y: 693 } : null,
      windowSize: { x: 984, y: 661 },
      previousClientCrop: prevCrop,
      previousFrameKey: prevKey,
      hwnd: '19007500',
    });
    if (next.needsWin32Query) {
      next = resolveVisualClientCropState({
        backend: 'ls_game_client_wgc',
        customUniAttrApplied: true,
        isVisualReady: readyState,
        visualAttr: appliedFillAttr,
        eventReadySize: readyState ? { x: 986, y: 693 } : null,
        windowSize: { x: 984, y: 661 },
        previousClientCrop: prevCrop,
        previousFrameKey: prevKey,
        hwnd: '19007500',
        win32Crop: dwmWin32Crop,
        win32Queried: true,
      });
    }
    assert.equal(next.sourceWidth, 984);
    assert.equal(next.sourceHeight, 661);
    const recomposed = composeLayerTransformWithClientCrop(
      fillLayer,
      1920,
      1080,
      60,
      2,
      next.clientCrop
    );
    assert.deepEqual(recomposed.transform.clip, { x: 1, y: 84.75, z: 1, w: 54.75 });
    prevCrop = next.clientCrop;
    prevKey = next.frameKey;
  }

  // Window resize after customUniAttrApplied=true invalidates frameKey and re-queries Win32 insets
  const resizedCrop = computeWindowClientCrop(
    { left: 50, top: 50, right: 1252, bottom: 882 },
    { left: 51, top: 81, right: 1251, bottom: 881 },
    false
  );
  const wResizedProbe = resolveVisualClientCropState({
    backend: 'ls_game_client_wgc',
    customUniAttrApplied: true,
    isVisualReady: true,
    visualAttr: { ...appliedFillAttr, size: { x: 1202, y: 832 } },
    eventReadySize: { x: 1202, y: 832 },
    windowSize: { x: 1200, y: 800 },
    previousClientCrop: prevCrop,
    previousFrameKey: prevKey,
    hwnd: '19007500',
  });
  assert.equal(wResizedProbe.needsWin32Query, true);
  const wResized = resolveVisualClientCropState({
    backend: 'ls_game_client_wgc',
    customUniAttrApplied: true,
    isVisualReady: true,
    visualAttr: { ...appliedFillAttr, size: { x: 1202, y: 832 } },
    eventReadySize: { x: 1202, y: 832 },
    windowSize: { x: 1200, y: 800 },
    previousClientCrop: prevCrop,
    previousFrameKey: prevKey,
    hwnd: '19007500',
    win32Crop: resizedCrop,
    win32Queried: true,
  });
  assert.equal(wResized.sourceWidth, 1200);
  assert.equal(wResized.sourceHeight, 800);
  assert.equal(wResized.clientCrop.insetTop, 31);

  // --- 2. Hooked game layer (ls_game) with active Fill crop: Sync 1 -> Sync 2 -> Sync 3 ---
  const gameFillLayer = {
    x: 0,
    y: 0,
    width: 1920,
    height: 1080,
    sourceWidth: 1280,
    sourceHeight: 720,
    cropLeft: 0,
    cropTop: 53.75,
    cropRight: 0,
    cropBottom: 53.75,
  };
  const gSync1 = resolveVisualClientCropState({
    backend: 'ls_game',
    customUniAttrApplied: false,
    isVisualReady: true,
    visualAttr: { size: { x: 1280, y: 720 }, transform: { clip: { x: 0, y: 0, z: 0, w: 0 } } },
    eventReadySize: { x: 1280, y: 720 },
    windowSize: { x: 1280, y: 720 },
    hwnd: '424242',
  });
  assert.equal(gSync1.clientCrop, null);
  assert.equal(gSync1.sourceWidth, 1280);
  assert.equal(gSync1.sourceHeight, 720);

  const gameAppliedAttr = composeLayerTransformWithClientCrop(
    gameFillLayer,
    1920,
    1080,
    60,
    2,
    gSync1.clientCrop
  );
  assert.deepEqual(gameAppliedAttr.transform.clip, { x: 0, y: 53.75, z: 0, w: 53.75 });

  // Sync 2 & Sync 3 on hooked game: GetVisualUniAttr echoes our Fill clip [0, 53.75, 0, 53.75];
  // must NEVER misinterpret it as MediaSDK window fallback insets or shrink 720 -> 612 -> 504.
  for (let i = 0; i < 2; i += 1) {
    const gNext = resolveVisualClientCropState({
      backend: 'ls_game',
      customUniAttrApplied: true,
      isVisualReady: true,
      visualAttr: gameAppliedAttr,
      eventReadySize: { x: 1280, y: 720 },
      windowSize: { x: 1280, y: 720 },
      previousClientCrop: null,
      previousFrameKey: gSync1.frameKey,
      hwnd: '424242',
    });
    assert.equal(gNext.clientCrop, null);
    assert.equal(gNext.sourceWidth, 1280);
    assert.equal(gNext.sourceHeight, 720);
    const gRecomposed = composeLayerTransformWithClientCrop(
      gameFillLayer,
      1920,
      1080,
      60,
      2,
      gNext.clientCrop
    );
    assert.deepEqual(gRecomposed.transform.clip, { x: 0, y: 53.75, z: 0, w: 53.75 });
  }

  // If MediaSDK fires OnVisualCaptureTypeChangeEvent(type=2 CAPTURE_TYPE_WGC) on an ls_game layer
  // after customUniAttrApplied=true, it requests Win32 insets instead of reading composed clip.
  const gNativeFallbackProbe = resolveVisualClientCropState({
    backend: 'ls_game',
    customUniAttrApplied: true,
    isVisualReady: true,
    visualAttr: appliedFillAttr,
    eventReadySize: { x: 986, y: 693 },
    windowSize: { x: 984, y: 661 },
    previousClientCrop: null,
    previousFrameKey: '',
    hwnd: '19007500',
    captureType: 2, // CAPTURE_TYPE_WGC
  });
  assert.equal(gNativeFallbackProbe.needsWin32Query, true);
  const gNativeFallback = resolveVisualClientCropState({
    backend: 'ls_game',
    customUniAttrApplied: true,
    isVisualReady: true,
    visualAttr: appliedFillAttr,
    eventReadySize: { x: 986, y: 693 },
    windowSize: { x: 984, y: 661 },
    previousClientCrop: null,
    previousFrameKey: '',
    hwnd: '19007500',
    captureType: 2,
    win32Crop: dwmWin32Crop,
    win32Queried: true,
  });
  assert.equal(gNativeFallback.sourceWidth, 984);
  assert.equal(gNativeFallback.sourceHeight, 661);
  assert.equal(gNativeFallback.clientCrop.insetTop, 31);
});

test('normalizeBoostCardListResponse handles empty, multiple cards, tier names, missing optional fields, and errors', () => {
  assert.equal(buildBoostCardListQuery(), 'ver=2');

  const empty = normalizeBoostCardListResponse({
    status_code: 0,
    data: { cards: [], flags: [] },
    extra: { now: 1734000000000 },
  });
  assert.deepEqual(empty, {
    ok: true,
    statusCode: 0,
    message: '',
    cards: [],
    total: 0,
  });

  const multi = normalizeBoostCardListResponse({
    status_code: 0,
    data: {
      cards: [
        {
          id: '7410001',
          tier: 3,
          goal_tier: 3,
          task_id: 'task_abc',
          task_source: 2,
          expire_time: 1760000000,
          effective_duration: 1800,
          list_shown: false,
        },
        {
          // Duplicate id must be skipped
          id: '7410001',
          goal_tier: 3,
          expire_time: 1760000000,
        },
        {
          // Invalid zero id must be skipped
          id: '0',
          goal_tier: 2,
        },
        {
          // Missing optional fields + upgraded tier 1 (goal_tier 4 -> Tier 1) + ms expire_time
          id: 7410002,
          goal_tier: 4,
          expire_time: 1760086400000,
        },
        {
          // Explicit name, status, and card_source
          id_str: '7410003',
          name: 'Creator Boost',
          status: 1,
          task_id: 'task_xyz',
          card_source: 'campaign',
          expire_time: 1760172800,
          effective_duration: 900,
        },
        {
          // Tier 5 (goal_tier 6 -> display level 5 per modal.00e4f184.js M map)
          id: '7410004',
          goal_tier: 6,
          task_source: 1,
          effective_duration: 3600,
        },
      ],
    },
  });
  assert.equal(multi.ok, true);
  assert.equal(multi.statusCode, 0);
  assert.equal(multi.message, '');
  assert.equal(multi.total, 4);
  assert.deepEqual(multi.cards, [
    {
      id: '7410001',
      taskId: 'task_abc',
      name: 'Tier 3 Boost Card',
      status: 0,
      expireTime: 1760000000,
      effectiveDurationSec: 1800,
      cardSource: '2',
    },
    {
      id: '7410002',
      taskId: '',
      name: 'Tier 1 Boost Card',
      status: 0,
      expireTime: 1760086400,
      effectiveDurationSec: 0,
      cardSource: '',
    },
    {
      id: '7410003',
      taskId: 'task_xyz',
      name: 'Creator Boost',
      status: 1,
      expireTime: 1760172800,
      effectiveDurationSec: 900,
      cardSource: 'campaign',
    },
    {
      id: '7410004',
      taskId: '',
      name: 'Tier 5 Boost Card',
      status: 0,
      expireTime: 0,
      effectiveDurationSec: 3600,
      cardSource: '1',
    },
  ]);

  const errResp = normalizeBoostCardListResponse({
    status_code: 20003,
    data: { prompts: 'Session expired' },
  });
  assert.deepEqual(errResp, {
    ok: false,
    statusCode: 20003,
    message: 'Session expired',
    cards: [],
    total: 0,
  });

  const malformed = normalizeBoostCardListResponse(null);
  assert.equal(malformed.ok, false);
  assert.equal(malformed.statusCode, -1);
  assert.deepEqual(malformed.cards, []);
  assert.equal(malformed.total, 0);
});

test('buildConsumeBoostCardPayload, ack payload, and consume response normalizer match 1.41.2 contract', () => {
  const missingRoom = buildConsumeBoostCardPayload({ cardId: '7410001' });
  assert.equal(missingRoom.ok, false);
  assert.equal(missingRoom.body, '');

  const zeroCard = buildConsumeBoostCardPayload({ roomId: '7717347040850955015', cardId: '0' });
  assert.equal(zeroCard.ok, false);

  const built = buildConsumeBoostCardPayload({
    roomId: '7717347040850955015',
    cardId: '7410001',
    taskId: 'task_abc',
  });
  assert.equal(built.ok, true);
  assert.equal(built.roomId, '7717347040850955015');
  assert.equal(built.cardId, '7410001');
  assert.equal(built.taskId, 'task_abc');
  const parsedBody = new URLSearchParams(built.body);
  assert.equal(parsedBody.get('card_id'), '7410001');
  assert.equal(parsedBody.get('room_id'), '7717347040850955015');
  assert.deepEqual(Array.from(parsedBody.keys()).sort(), ['card_id', 'room_id']);

  const okConsume = normalizeConsumeBoostCardResponse(
    { status_code: 0, data: { boost_end_time: 1760001800 } },
    'task_abc'
  );
  assert.deepEqual(okConsume, {
    ok: true,
    statusCode: 0,
    message: '',
    taskId: 'task_abc',
    endTime: 1760001800,
  });

  const alreadyUsed = normalizeConsumeBoostCardResponse({ status_code: 4003079, data: {} }, 'task_abc');
  assert.equal(alreadyUsed.ok, false);
  assert.equal(alreadyUsed.statusCode, 4003079);
  assert.match(alreadyUsed.message, /one boost card per LIVE/i);
  assert.equal(alreadyUsed.endTime, 0);

  const ackDefault = buildAckBoostCardPayload({ roomId: '7717347040850955015' });
  assert.equal(ackDefault.ok, true);
  assert.equal(ackDefault.ackType, 2);
  assert.equal(ackDefault.body, 'room_id=7717347040850955015&ack_type=2');

  const ackNewTip = buildAckBoostCardPayload({ roomId: '7717347040850955015', ackType: 1 });
  assert.equal(ackNewTip.ok, true);
  assert.equal(ackNewTip.body, 'room_id=7717347040850955015&ack_type=1');

  assert.equal(buildAckBoostCardPayload({ roomId: '' }).ok, false);
  assert.deepEqual(normalizeAckBoostCardResponse({ status_code: 0 }), { ok: true, statusCode: 0 });
  assert.deepEqual(normalizeAckBoostCardResponse({ status_code: 500 }), { ok: false, statusCode: 500 });
});

test('buildBoostedUsersQuery and normalizeBoostedUsersResponse parse total_users and clamp invalid values', () => {
  assert.equal(buildBoostedUsersQuery({}).ok, false);
  assert.equal(buildBoostedUsersQuery({ roomId: '0' }).ok, false);

  const queryBuilt = buildBoostedUsersQuery({ roomId: '7717347040850955015', taskId: 'task_abc' });
  assert.equal(queryBuilt.ok, true);
  assert.equal(queryBuilt.query, 'room_id=7717347040850955015&need_points=true');

  assert.deepEqual(
    normalizeBoostedUsersResponse({
      status_code: 0,
      data: { total_users: 147, points: [{ timestamp: 1760000000, users: 12 }] },
    }),
    { ok: true, statusCode: 0, boostedUsers: 147 }
  );

  assert.deepEqual(
    normalizeBoostedUsersResponse({
      status_code: 0,
      data: { total_users: -5 },
    }),
    { ok: true, statusCode: 0, boostedUsers: 0 }
  );

  assert.deepEqual(
    normalizeBoostedUsersResponse({
      status_code: 0,
      data: {},
    }),
    { ok: true, statusCode: 0, boostedUsers: 0 }
  );

  assert.deepEqual(
    normalizeBoostedUsersResponse({
      status_code: 40001,
      data: { total_users: 99 },
    }),
    { ok: false, statusCode: 40001, boostedUsers: 0 }
  );
});

test('buildVisualFilterPayload encodes Chroma Key, Color Correction, Sharpen, Corner, Border, and LUT into real MediaSDK protos', (t) => {
  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);
  const Req = codec.root.lookupType('ls_visualfilter.Create.Request');

  const ck = buildVisualFilterPayload({
    kind: 'chroma_key',
    enabled: true,
    color: 0x00ff00,
    similarity: 42,
    smoothness: 12,
    spill: 15,
    opacity: 95,
  });
  assert.equal(ck.filterType, VISUAL_FILTER_TYPE.VISUAL_FILTER_CHROMA_KEY);
  const decodedCk = Req.decode(codec.encodeRpcCall('ls_visualfilter.Create', 'f1', ck).serializedData);
  assert.equal(decodedCk.filterType, 5);
  assert.equal(decodedCk.visualFilter.chromaKeyFilter.color, 0x00ff00);
  assert.equal(decodedCk.visualFilter.chromaKeyFilter.similarity, 42);

  const cc = buildVisualFilterPayload({
    kind: 'color_correction',
    enabled: true,
    brightness: 10,
    contrast: 15,
    saturation: -100,
    hueShift: 30,
    opacity: 80,
  });
  const decodedCc = Req.decode(codec.encodeRpcCall('ls_visualfilter.Create', 'f2', cc).serializedData);
  assert.equal(decodedCc.filterType, 4);
  assert.equal(decodedCc.visualFilter.colorAdjustFilter.saturation, -100);
  assert.equal(decodedCc.visualFilter.colorAdjustFilter.opacity, 80);

  const sharp = buildVisualFilterPayload({ kind: 'sharpen', enabled: true, sharpness: 0.35 });
  const decodedSharp = Req.decode(codec.encodeRpcCall('ls_visualfilter.Create', 'f3', sharp).serializedData);
  assert.equal(decodedSharp.filterType, 8);
  assert.ok(Math.abs(decodedSharp.visualFilter.sharpnessFilter.sharpness - 0.35) < 1e-5);

  const corner = buildVisualFilterPayload({ kind: 'rounded_corners', enabled: true, radius: 32 });
  assert.equal(corner.filterType, 1);
  assert.equal(corner.visualFilter.cornerFilter.cornerInfo.left, 32);

  const border = buildVisualFilterPayload({ kind: 'border', enabled: true, color: 0xe11d48, width: 6, opacity: 100 });
  assert.equal(border.filterType, 2);
  assert.equal(border.visualFilter.edgeFilter.edgeWidth, 6);

  assert.equal(buildVisualFilterPayload({ kind: 'apply_lut', filePath: '' }), null);
  const lut = buildVisualFilterPayload({ kind: 'apply_lut', filePath: 'C:\\luts\\film.cube', amount: 0.75 });
  assert.equal(lut.filterType, 7);
  assert.equal(lut.visualFilter.colorLutFilter.amount, 0.75);
});

test('buildAudioSettingParam, buildFavCreateParam, buildRecordStreamConfig, and buildCanvasTransitionFilterPayload encode into 1.41.2 protos', (t) => {
  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);

  const audioSetting = buildAudioSettingParam({
    volume: 1.25,
    muted: false,
    syncOffsetMs: 120,
    mono: true,
    balance: -0.5,
    monitorType: 'monitor_and_output',
  });
  assert.deepEqual(audioSetting, {
    volume: 1.25,
    mute: false,
    syncOffset: 120,
    downMixMono: true,
    balanceing: -0.5,
    monitorType: 3,
  });
  assert.equal(normalizeAudioMonitorType('monitor_only'), 2);
  assert.equal(normalizeAudioMonitorType('stream'), 1);
  assert.equal(normalizeAecOption('open'), 1);
  assert.equal(normalizeAecOption('auto'), 2);
  assert.equal(normalizeAecOption('off'), 0);

  const favParam = buildFavCreateParam({
    mediaPath: 'C:\\Videos\\intro.mp4',
    mediaLoop: true,
    mediaHardDecode: true,
    mediaRestartOnActive: true,
    mediaVolume: 0.8,
  });
  const favEnv = codec.encodeRpcCall('ls_fav.Create', 'fav1', {
    visualUniAttr: { type: 4, visible: true },
    createParam: favParam,
  });
  const FavReq = codec.root.lookupType('ls_fav.Create.Request');
  const decodedFav = FavReq.decode(favEnv.serializedData);
  assert.equal(decodedFav.createParam.materialParam.path, 'C:\\Videos\\intro.mp4');
  assert.equal(decodedFav.createParam.materialParam.loop, true);
  assert.equal(decodedFav.createParam.enableHardDecode, true);

  const rec = buildRecordStreamConfig({
    streamId: 'rec_test_1',
    outputPath: 'C:\\Videos\\out.mp4',
    bitrateKbps: 10000,
    preferredVideoCodec: 'H264_NVENC_EX',
    availableVideoEncoders: [{ name: 'H264_NVENC_EX', codec: 'h264', hardware: true }],
    availableAudioEncoders: ['FDK_AAC'],
  });
  const recEnv = codec.encodeRpcCall('ls_rtmp.StartStream', 'rec1', {
    streams: [rec.streamConfig],
    reason: 1, // START_RECORD
  });
  const StartReq = codec.root.lookupType('ls_rtmp.StartStream.Request');
  const decodedRec = StartReq.decode(recEnv.serializedData);
  assert.equal(decodedRec.reason, 1);
  assert.equal(decodedRec.streams[0].streamInfo.type, 2);
  assert.equal(decodedRec.streams[0].streamInfo.url, 'C:\\Videos\\out.mp4');
  assert.equal(decodedRec.streams[0].audioCodec.codecName, 'FDK_AAC');

  assert.equal(buildCanvasTransitionFilterPayload({ kind: 'cut', durationMs: 300 }), null);
  const fade = buildCanvasTransitionFilterPayload({ kind: 'fade', durationMs: 450 });
  const CfReq = codec.root.lookupType('ls_canvasfilter.Create.Request');
  const decodedFade = CfReq.decode(codec.encodeRpcCall('ls_canvasfilter.Create', 'cf1', fade).serializedData);
  assert.equal(decodedFade.filterType, 1);
  assert.equal(decodedFade.canvasFilter.transitionFilter.transitionType, 4);
  assert.equal(Number(decodedFade.canvasFilter.transitionFilter.durationMs), 450);
});

test('detectDefaultAudioChanges detects Windows default input/output switches while preserving explicit devices', () => {
  const entries = [
    ['aud_spk', { kind: 'speaker', deviceId: 'spk_old', usesDefault: true }],
    ['aud_mic', { kind: 'mic', deviceId: 'mic_old', usesDefault: true }],
    ['aud_pinned', { kind: 'mic', deviceId: 'mic_pinned', usesDefault: false }],
    ['aud_app', { kind: 'app', deviceId: '4242', usesDefault: false }],
  ];
  const changes = detectDefaultAudioChanges(
    entries,
    { id: 'mic_new_usb', name: 'USB Mic' },
    { id: 'spk_new_headset', name: 'Headset' }
  );
  assert.equal(changes.length, 2);
  assert.equal(changes[0].clientAid, 'aud_spk');
  assert.equal(changes[0].newDeviceId, 'spk_new_headset');
  assert.equal(changes[1].clientAid, 'aud_mic');
  assert.equal(changes[1].newDeviceId, 'mic_new_usb');

  // No changes when IDs already match current system defaults
  const noChanges = detectDefaultAudioChanges(
    [
      ['aud_spk', { kind: 'speaker', deviceId: 'spk_new_headset', usesDefault: true }],
      ['aud_mic', { kind: 'mic', deviceId: 'mic_new_usb', usesDefault: true }],
    ],
    { id: 'mic_new_usb', name: 'USB Mic' },
    { id: 'spk_new_headset', name: 'Headset' }
  );
  assert.equal(noChanges.length, 0);
});

test('filterEnumeratedCaptureWindows excludes TikTok LIVE Studio Lite self windows from Game and Window capture', () => {
  const raw = [
    { hwnd: '101', titleName: 'TikTok LIVE Studio Lite', executeName: 'tiktok-studio-lite.exe' },
    { hwnd: '102', titleName: 'TikTok Studio Lite', executeName: 'C:\\app\\tiktok-studio-lite.running.120000.exe' },
    { hwnd: '103', titleName: 'Hidden Host', executeName: 'TikTok LIVE Studio.exe' },
    { hwnd: '104', titleName: 'Media Helper', executeName: 'MediaSDK_Server.exe' },
    { hwnd: '105', titleName: '   ', executeName: 'javaw.exe' },
    { hwnd: '106', titleName: 'Minecraft 1.21.4', executeName: 'javaw.exe' },
  ];
  assert.equal(isSelfStudioWindow(raw[0]), true);
  assert.equal(isSelfStudioWindow(raw[5]), false);
  const filtered = filterEnumeratedCaptureWindows(raw);
  assert.equal(filtered.length, 1);
  assert.equal(filtered[0].titleName, 'Minecraft 1.21.4');

  const merged = mergeCaptureWindows(
    [{ hwnd: '106', titleName: 'Minecraft 1.21.4', executeName: 'javaw.exe' }],
    [
      { hwnd: '106', titleName: 'Minecraft 1.21.4', executeName: 'javaw.exe' },
      { hwnd: '201', titleName: 'Discord', executeName: 'Discord.exe' },
      { hwnd: '202', titleName: 'Program Manager', executeName: 'explorer.exe' },
      { hwnd: '101', titleName: 'TikTok LIVE Studio Lite', executeName: 'tiktok-studio-lite.exe' },
    ]
  );
  assert.equal(merged.length, 2);
  assert.equal(merged[0].titleName, 'Minecraft 1.21.4');
  assert.equal(merged[1].titleName, 'Discord');
});

test('createWebcastImCodec round-trips gzipped PushFrame, ack/hb frames, and Chat/Gift/Follow/Share/Like/Join/Sub/Viewer messages', () => {
  const zlib = require('node:zlib');
  const codec = createWebcastImCodec();

  const chatBuf = codec.ChatMessage.encode({
    common: { msg_id: '1001', create_time: '1765000001000' },
    user: {
      id: '42',
      nickname: 'Raka',
      display_id: 'raka_gg',
      avatar_thumb: { url_list: ['https://p16-sign-sg.tiktokcdn.com/raka.webp'] },
      follow_info: { follow_status: '1' },
      pay_grade: { level: '21' },
      fans_club: { data: { club_name: 'Team', level: 4 } },
    },
    content: 'gas mabar minecraft!',
  }).finish();

  const giftBuf = codec.GiftMessage.encode({
    common: { msg_id: '1002', create_time: '1765000002000' },
    gift_id: '5655',
    repeat_count: '5',
    combo_count: '5',
    repeat_end: 0,
    group_id: 'grp_9',
    user: { id: '77', nickname: 'Nadia', display_id: 'nadia_live' },
    gift: { id: '5655', name: 'Rose', diamond_count: 1, combo: true },
  }).finish();

  const followBuf = codec.SocialMessage.encode({
    common: { msg_id: '1003', create_time: '1765000003000' },
    user: { id: '88', nickname: 'Dika', display_id: 'dika01' },
    action: String(IM_SOCIAL_ACTION.FOLLOW),
    follow_count: '12',
  }).finish();

  const shareBuf = codec.SocialMessage.encode({
    common: { msg_id: '1004', create_time: '1765000004000' },
    user: { id: '89', nickname: 'Budi', display_id: 'budi_tv' },
    action: String(IM_SOCIAL_ACTION.SHARE),
    share_count: '4',
  }).finish();

  const likeBuf = codec.LikeMessage.encode({
    common: { msg_id: '1005', create_time: '1765000005000' },
    user: { id: '90', nickname: 'Sari', display_id: 'sari99' },
    count: '15',
    total: '420',
  }).finish();

  const joinBuf = codec.MemberMessage.encode({
    common: { msg_id: '1006', create_time: '1765000006000' },
    user: { id: '91', nickname: 'Eko', display_id: 'eko_id' },
    member_count: '38',
    action: String(IM_MEMBER_ACTION.ENTER),
  }).finish();

  const subBuf = codec.SubNotifyMessage.encode({
    common: { msg_id: '1007', create_time: '1765000007000' },
    user: { id: '92', nickname: 'Tia', display_id: 'tia_sub' },
    sub_month: '3',
  }).finish();

  const seqBuf = codec.RoomUserSeqMessage.encode({
    common: { msg_id: '1008' },
    total: '64',
    total_user: '250',
  }).finish();

  const respBytes = codec.Response.encode({
    messages: [
      { method: 'WebcastChatMessage', payload: chatBuf, msg_id: '1001' },
      { method: 'WebcastGiftMessage', payload: giftBuf, msg_id: '1002' },
      { method: 'WebcastSocialMessage', payload: followBuf, msg_id: '1003' },
      { method: 'WebcastSocialMessage', payload: shareBuf, msg_id: '1004' },
      { method: 'WebcastLikeMessage', payload: likeBuf, msg_id: '1005' },
      { method: 'WebcastMemberMessage', payload: joinBuf, msg_id: '1006' },
      { method: 'WebcastSubNotifyMessage', payload: subBuf, msg_id: '1007' },
      { method: 'WebcastRoomUserSeqMessage', payload: seqBuf, msg_id: '1008' },
    ],
    cursor: 'cur_abc',
    fetch_interval: '1500',
    internal_ext: 'ext_xyz',
    fetch_type: 1,
    route_params: { wrss: 'sg1' },
    heartbeat_duration: '10000',
    need_ack: true,
    push_server: 'wss://webcast-ws.tiktokv.com/webcast/im/push/',
  }).finish();

  const gz = zlib.gzipSync(Buffer.from(respBytes));
  const frameBytes = codec.PushFrame.encode({
    seqid: '1',
    logid: '998877',
    headers: [{ key: 'compress_type', value: 'gzip' }],
    payload_type: 'msg',
    payload: gz,
  }).finish();

  const decoded = codec.decodePushFrame(frameBytes);
  assert.equal(decoded.compressed, true);
  assert.equal(decoded.logid, '998877');
  assert.equal(decoded.response.needAck, true);
  assert.equal(decoded.response.cursor, 'cur_abc');
  assert.equal(decoded.response.routeParams.wrss, 'sg1');

  const norm = codec.normalizeImMessages(decoded.response.messages);
  assert.equal(norm.viewerCount, 64);
  assert.equal(norm.totalLikes, 420);
  assert.equal(norm.events.length, 7);
  assert.equal(norm.events[0].kind, 'chat');
  assert.equal(norm.events[0].text, 'gas mabar minecraft!');
  assert.equal(norm.events[0].avatarUrl, 'https://p16-sign-sg.tiktokcdn.com/raka.webp');
  assert.equal(norm.events[0].isFollower, true);
  assert.equal(norm.events[0].badgeLevel, 21);
  assert.equal(norm.events[0].fanTier, 'IV');
  assert.equal(norm.events[1].kind, 'gift');
  assert.equal(norm.events[1].giftName, 'Rose');
  assert.equal(norm.events[1].count, 5);
  assert.equal(norm.events[1].diamonds, 5);
  assert.equal(norm.events[2].kind, 'follow');
  assert.equal(norm.events[3].kind, 'share');
  assert.equal(norm.events[4].kind, 'like');
  assert.equal(norm.events[5].kind, 'join');
  assert.equal(norm.events[6].kind, 'subscribe');
  assert.equal(norm.events[6].text, 'subscribed (3 months)');

  const ack = codec.decodePushFrame(codec.encodeAckFrame('998877', 'ext_xyz'));
  assert.equal(ack.payloadType, 'ack');
  assert.equal(ack.logid, '998877');
  const hb = codec.decodePushFrame(codec.encodeHeartbeatFrame());
  assert.equal(hb.payloadType, 'hb');

  const fetchUrl = buildImFetchUrl({ roomId: '750123', deviceId: 'dev1', cursor: 'c1' });
  assert.ok(fetchUrl.includes('/webcast/im/fetch/'));
  assert.ok(fetchUrl.includes('room_id=750123'));
  assert.ok(fetchUrl.includes('identity=anchor'));
  assert.ok(fetchUrl.includes('resp_content_type=protobuf'));

  const wsUrl = buildImWebSocketUrl({
    pushServer: 'wss://webcast-ws.tiktokv.com/webcast/im/push/',
    routeParams: { wrss: 'sg1' },
    roomId: '750123',
    cursor: 'c1',
  });
  assert.ok(wsUrl.startsWith('wss://webcast-ws.tiktokv.com/webcast/im/push/?'));
  assert.ok(wsUrl.includes('compress=gzip'));
  assert.ok(wsUrl.includes('wrss=sg1'));

  const chatBody = buildRoomChatPayload({ roomId: '750123', content: 'halo guys', nowMs: 1765000009999 });
  assert.deepEqual(chatBody, {
    room_id: '750123',
    content: 'halo guys',
    client_start_timestamp_millisecond: 1765000009999,
  });
});

test('dynamic game resize 854x480 -> 1920x1009 supersedes stale OnVisualReadyEvent size and recomputes scale instead of quarter-cropping', () => {
  // Reproduces real live session bug: Minecraft starts at 854x480, then maximizes to 1920x1009
  // after OpenGL GPU hook attaches (captureType=4). Live visualAttr.size must win over stale
  // startup eventReadySize=854x480 so scale drops from 1.50x to 0.667x cleanly.
  const staleWindowCrop = {
    valid: true,
    frameWidth: 854,
    frameHeight: 480,
    clientWidth: 851,
    clientHeight: 448,
    insetLeft: 1,
    insetTop: 31,
    insetRight: 2,
    insetBottom: 0,
  };

  assert.equal(
    shouldResyncDynamicVisual({
      liveWidth: 1920,
      liveHeight: 1009,
      appliedRawWidth: 854,
      appliedRawHeight: 480,
    }),
    true
  );
  assert.equal(
    shouldResyncDynamicVisual({
      liveWidth: 1920,
      liveHeight: 1009,
      appliedRawWidth: 1920,
      appliedRawHeight: 1009,
    }),
    false
  );
  assert.equal(
    shouldResyncDynamicVisual({
      liveWidth: 854,
      liveHeight: 480,
      appliedRawWidth: 854,
      appliedRawHeight: 480,
      captureType: 4,
      appliedCaptureType: 2,
    }),
    true
  );

  const resolved = resolveVisualClientCropState({
    backend: 'ls_game',
    customUniAttrApplied: true,
    isVisualReady: true,
    visualAttr: { size: { x: 1920, y: 1009 } },
    eventReadySize: { x: 854, y: 480 }, // stale startup size
    eventTransformSize: { x: 1920, y: 1009 },
    windowSize: { x: 854, y: 480 },
    previousClientCrop: staleWindowCrop,
    previousFrameKey: '123:854x480:854x480',
    hwnd: '123',
    captureType: 4, // CAPTURE_TYPE_GAME_INJECT_TEXTURE
  });

  assert.equal(resolved.clientCrop, null);
  assert.equal(resolved.sourceWidth, 1920);
  assert.equal(resolved.sourceHeight, 1009);

  // Even if entry.layer still carries stale 854x480 from Rust, resolveLayerWithLiveSourceSize
  // uses entry.sourceWidth/sourceHeight so scale_x immediately becomes 1280/1920 = 0.6667!
  const staleLayer = {
    x: 0,
    y: 0,
    width: 1280,
    height: 720,
    sourceWidth: 854,
    sourceHeight: 480,
  };
  const liveLayer = resolveLayerWithLiveSourceSize(staleLayer, {
    backend: 'ls_game',
    sourceWidth: resolved.sourceWidth,
    sourceHeight: resolved.sourceHeight,
  });
  const uniAttr = composeLayerTransformWithClientCrop(liveLayer, 1280, 720, 30, 2, resolved.clientCrop);
  assert.equal(uniAttr.size.x, 1920);
  assert.equal(uniAttr.size.y, 1009);
  assert.ok(Math.abs(uniAttr.transform.scale.x - 1280 / 1920) < 1e-4);
  assert.ok(Math.abs(uniAttr.transform.scale.y - 720 / 1009) < 1e-4);
  assert.deepEqual(uniAttr.transform.clip, { x: 0, y: 0, z: 0, w: 0 });
});

test('selectPreferredImageUrl prefers JPEG/PNG over WebP/HEIC and preserves signed CDN query parameters verbatim', () => {
  const thumb = {
    url_list: [
      'https://p16-sign-sg.tiktokcdn.com/avt/abc~tplv-tiktokx-cropcenter:100:100.heic?x-expires=179&x-signature=sig1',
      'https://p16-sign-sg.tiktokcdn.com/avt/abc~tplv-tiktokx-cropcenter:100:100.webp?x-expires=179&x-signature=sig2',
      'https://p16-sign-sg.tiktokcdn.com/avt/abc~tplv-tiktokx-cropcenter:100:100.jpeg?x-expires=179&x-signature=sig3',
    ],
  };
  assert.equal(
    selectPreferredImageUrl(thumb),
    'https://p16-sign-sg.tiktokcdn.com/avt/abc~tplv-tiktokx-cropcenter:100:100.jpeg?x-expires=179&x-signature=sig3'
  );
  assert.deepEqual(collectOrderedImageUrls(thumb), [
    'https://p16-sign-sg.tiktokcdn.com/avt/abc~tplv-tiktokx-cropcenter:100:100.jpeg?x-expires=179&x-signature=sig3',
    'https://p16-sign-sg.tiktokcdn.com/avt/abc~tplv-tiktokx-cropcenter:100:100.webp?x-expires=179&x-signature=sig2',
    'https://p16-sign-sg.tiktokcdn.com/avt/abc~tplv-tiktokx-cropcenter:100:100.heic?x-expires=179&x-signature=sig1',
  ]);

  // Falls back cleanly to avatar_large if thumb/medium are absent
  const largeOnly = {
    url_list: ['https://p16-sign-sg.tiktokcdn.com/avt/large.webp?x-signature=sig4'],
  };
  assert.equal(
    selectPreferredImageUrl(null, undefined, largeOnly),
    'https://p16-sign-sg.tiktokcdn.com/avt/large.webp?x-signature=sig4'
  );

  // Magic-byte validation accepts PNG, JPEG, and WebP while rejecting HTML/403 text
  assert.equal(
    isSupportedRawAvatarBuffer(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0])),
    true
  );
  assert.equal(
    isSupportedRawAvatarBuffer(Buffer.from([0xff, 0xd8, 0xff, 0xe0, 0, 16, 0x4a, 0x46, 0x49, 0x46, 0, 1])),
    true
  );
  assert.equal(
    isSupportedRawAvatarBuffer(Buffer.from('RIFF\x24\x00\x00\x00WEBPVP8 ', 'latin1')),
    true
  );
  assert.equal(isSupportedRawAvatarBuffer(Buffer.from('<html>403 Forbidden</html>', 'utf8')), false);
});

test('shouldUseMediaSdkSceneTransition activates dual-scene SwitchScene transitions only on real cross-scene non-cut switches', (t) => {
  const base = {
    fromClientSceneId: 'scene_1',
    toClientSceneId: 'scene_2',
    fromLayoutMode: 0,
    toLayoutMode: 0,
    usingLayoutScene: true,
    hasActiveCanvas: true,
    transition: { kind: 'fade', durationMs: 350, direction: 0, color: 0 },
  };
  assert.equal(shouldUseMediaSdkSceneTransition(base), true);
  assert.equal(
    shouldUseMediaSdkSceneTransition({
      ...base,
      transition: { kind: 'slide', durationMs: 400, direction: 1, color: 0 },
    }),
    true
  );
  assert.equal(
    shouldUseMediaSdkSceneTransition({
      ...base,
      transition: { kind: 'fade_to_color', durationMs: 500, direction: 0, color: 0x112233 },
    }),
    true
  );
  // Same scene edit must stay in-place without triggering a scene transition
  assert.equal(
    shouldUseMediaSdkSceneTransition({ ...base, toClientSceneId: 'scene_1' }),
    false
  );
  // Cut transition switches in-place
  assert.equal(
    shouldUseMediaSdkSceneTransition({
      ...base,
      transition: { kind: 'cut', durationMs: 300, direction: 0, color: 0 },
    }),
    false
  );
  // Orientation change recreates canvas cleanly instead of cross-orientation transition
  assert.equal(
    shouldUseMediaSdkSceneTransition({ ...base, toLayoutMode: 1 }),
    false
  );

  // Verify OnTransitionFinishedEvent protobuf decodes cleanly against real MediaSDK schema
  const protoPath = ensureProtoJsonPathOrSkip(t);
  if (!protoPath) return;
  const codec = createProtoCodec(protoPath);
  const EvtType = codec.root.lookupType('ls_state.Callback.Canvas.OnTransitionFinishedEvent');
  const buf = Buffer.from(
    EvtType.encode(
      EvtType.create({ transitionId: 'tr_9', oldCanvasId: 'canvas_old_1' })
    ).finish()
  );
  const decoded = codec.decodeEventPayload(
    'ls_state.Callback.Canvas.OnTransitionFinishedEvent',
    buf
  );
  assert.equal(decoded.transitionId, 'tr_9');
  assert.equal(decoded.oldCanvasId, 'canvas_old_1');
});

test('named pipe IPC rejects wrong secret, enforces 1 verified client per pipe, and never overwrites resSocket', async () => {
  const secret = crypto.randomBytes(32).toString('hex');
  assert.equal(verifyPipeHelloLine(JSON.stringify({ hello: secret }), secret), true);
  assert.equal(verifyPipeHelloLine(JSON.stringify({ hello: 'wrong' }), secret), false);
  assert.equal(
    verifyPipeHelloLine(JSON.stringify({ hello: '0'.repeat(secret.length) }), secret),
    false
  );
  assert.equal(verifyPipeHelloLine('not-json', secret), false);
  assert.equal(verifyPipeHelloLine(JSON.stringify({ hello: secret }), ''), false);

  const token = crypto.randomBytes(16).toString('hex');
  const reqPipe = `\\\\.\\pipe\\ttl_test_req_${token}`;
  const resPipe = `\\\\.\\pipe\\ttl_test_res_${token}`;

  let readyCount = 0;
  let activeResSocket = null;
  const receivedRpcs = [];

  const servers = createAuthenticatedPipeServers({
    reqPipe,
    resPipe,
    secret,
    handshakeTimeoutMs: 250,
    onBothReady: (resSock) => {
      readyCount += 1;
      activeResSocket = resSock;
      resSock.write(JSON.stringify({ event: 'bridge.ready', data: { ok: true } }) + '\n');
    },
    onRpcLine: (line) => {
      receivedRpcs.push(line);
      if (activeResSocket && !activeResSocket.destroyed) {
        activeResSocket.write(JSON.stringify({ id: 1, ok: true, result: { line } }) + '\n');
      }
    },
  });

  await Promise.all([
    new Promise((resolve) => servers.resServer.once('listening', resolve)),
    new Promise((resolve) => servers.reqServer.once('listening', resolve)),
  ]);

  try {
    // 1. Wrong secret on both pipes must be rejected without triggering ready or RPCs
    const badResClosed = new Promise((resolve) => {
      const s = net.connect(resPipe, () => {
        s.write(JSON.stringify({ hello: 'bad_secret' }) + '\n');
      });
      s.on('close', () => resolve(true));
      s.on('error', () => {});
    });
    const badReqClosed = new Promise((resolve) => {
      const s = net.connect(reqPipe, () => {
        s.write(JSON.stringify({ hello: 'bad_secret' }) + '\n');
        s.write(JSON.stringify({ id: 99, method: 'auth.logout' }) + '\n');
      });
      s.on('close', () => resolve(true));
      s.on('error', () => {});
    });
    assert.equal(await badResClosed, true);
    assert.equal(await badReqClosed, true);
    assert.equal(readyCount, 0);
    assert.equal(activeResSocket, null);
    assert.equal(receivedRpcs.length, 0);

    // 2. Valid handshake on resPipe alone must NOT fire bridge.ready yet
    const resLines = [];
    const goodRes = net.connect(resPipe, () => {
      goodRes.write(JSON.stringify({ hello: secret }) + '\n');
    });
    goodRes.setEncoding('utf8');
    let resBuf = '';
    goodRes.on('data', (chunk) => {
      resBuf += chunk;
      let nl;
      while ((nl = resBuf.indexOf('\n')) >= 0) {
        resLines.push(JSON.parse(resBuf.slice(0, nl)));
        resBuf = resBuf.slice(nl + 1);
      }
    });
    await new Promise((r) => setTimeout(r, 60));
    assert.equal(readyCount, 0);

    // 3. Valid handshake on reqPipe triggers bridge.ready once and processes RPC
    const goodReq = net.connect(reqPipe, () => {
      goodReq.write(JSON.stringify({ hello: secret }) + '\n');
      goodReq.write(JSON.stringify({ id: 1, method: 'bridge.ping' }) + '\n');
    });

    await new Promise((resolve, reject) => {
      const deadline = Date.now() + 2000;
      const poll = () => {
        if (resLines.length >= 2) return resolve();
        if (Date.now() > deadline) return reject(new Error('Timed out waiting for ready + rpc'));
        setTimeout(poll, 20);
      };
      poll();
    });

    assert.equal(readyCount, 1);
    assert.equal(resLines[0].event, 'bridge.ready');
    assert.equal(resLines[1].ok, true);
    assert.equal(receivedRpcs.length, 1);
    const originalResSocket = servers.getResSocket();
    assert.ok(originalResSocket);

    // 4. Both servers must have stopped listening; any 2nd connection attempt must fail and NOT overwrite resSocket
    assert.equal(servers.resServer.listening, false);
    assert.equal(servers.reqServer.listening, false);
    const attemptSecond = (pipePath) =>
      new Promise((resolve) => {
        let settled = false;
        const done = (val) => {
          if (settled) return;
          settled = true;
          clearTimeout(t);
          resolve(val);
        };
        const s = net.connect(pipePath, () => {
          s.write(JSON.stringify({ hello: secret }) + '\n');
        });
        const t = setTimeout(() => {
          s.destroy();
          done(true);
        }, 300);
        s.on('error', () => done(true));
        s.on('close', () => done(true));
      });
    assert.equal(await attemptSecond(resPipe), true);
    assert.equal(await attemptSecond(reqPipe), true);
    assert.equal(servers.getResSocket(), originalResSocket);
    assert.equal(readyCount, 1);

    goodReq.destroy();
    goodRes.destroy();
  } finally {
    servers.closeAll();
  }
});

test('validateBrowserSourceUrl accepts http/https overlay links and rejects unsafe schemes', () => {
  assert.equal(
    validateBrowserSourceUrl('https://sociabuzz.com/user/tribe/alert'),
    'https://sociabuzz.com/user/tribe/alert'
  );
  assert.equal(
    validateBrowserSourceUrl('https://saweria.co/overlays/alert?streamKey=abc123'),
    'https://saweria.co/overlays/alert?streamKey=abc123'
  );
  assert.equal(validateBrowserSourceUrl('http://127.0.0.1:8080/overlay'), 'http://127.0.0.1:8080/overlay');
  assert.equal(validateBrowserSourceUrl('file:///C:/Windows/win.ini'), null);
  assert.equal(validateBrowserSourceUrl('javascript:alert(1)'), null);
  assert.equal(validateBrowserSourceUrl(''), null);
});

test('orderVisualIdsTopToBottom reverses bottom-to-top OBS layers for MediaSDK ResetOrder', () => {
  const bottomToTop = ['game_capture_bottom', 'display_capture_top'];
  const topToBottom = orderVisualIdsTopToBottom(bottomToTop);
  assert.deepEqual(topToBottom, ['display_capture_top', 'game_capture_bottom']);
  assert.deepEqual(bottomToTop, ['game_capture_bottom', 'display_capture_top']);
});

test('normalizeConsoleMessageArgs handles legacy positional and modern Electron event shapes', () => {
  const legacy = normalizeConsoleMessageArgs({}, 2, 'Ably reconnecting', 42, 'https://sociabuzz.com/app.js');
  assert.deepEqual(legacy, {
    level: 'warn',
    message: 'Ably reconnecting',
    line: 42,
    sourceId: 'https://sociabuzz.com/app.js',
  });

  const legacyErr = normalizeConsoleMessageArgs({}, 3, 'Uncaught ReferenceError', 0, '');
  assert.deepEqual(legacyErr, {
    level: 'error',
    message: 'Uncaught ReferenceError',
    line: 0,
    sourceId: '',
  });

  const modern = normalizeConsoleMessageArgs({
    level: 'warning',
    message: 'hidden, suara baru ikut muted.',
    lineNumber: 128,
    sourceId: 'https://sociabuzz.com/pro/tribe/alert1/v3',
  });
  assert.deepEqual(modern, {
    level: 'warn',
    message: 'hidden, suara baru ikut muted.',
    line: 128,
    sourceId: 'https://sociabuzz.com/pro/tribe/alert1/v3',
  });

  const modernLineAlias = normalizeConsoleMessageArgs({
    level: 'info',
    message: 'connected',
    line: 7,
    sourceId: 'widget.js',
  });
  assert.deepEqual(modernLineAlias, {
    level: 'info',
    message: 'connected',
    line: 7,
    sourceId: 'widget.js',
  });
});

test('truncateDebugLogBuffer returns null under limit and keeps tail with marker over limit', () => {
  const small = Buffer.from('line1\nline2\n', 'utf8');
  assert.equal(truncateDebugLogBuffer(small, 1024, 256), null);

  const lines = [];
  for (let i = 0; i < 100; i += 1) {
    lines.push(`entry-${String(i).padStart(3, '0')}: payload-data-here`);
  }
  const big = Buffer.from(lines.join('\n') + '\n', 'utf8');
  const trimmed = truncateDebugLogBuffer(big, 512, 200);
  assert.ok(Buffer.isBuffer(trimmed));
  assert.ok(trimmed.length <= 512);
  const text = trimmed.toString('utf8');
  assert.ok(text.startsWith('[log truncated]\n'));
  assert.ok(text.includes('entry-099: payload-data-here'));
  assert.ok(!text.includes('entry-000: payload-data-here'));
});

test('buildBrowserVisibilityOverrideScript overrides visibilityState, hidden, and hasFocus', () => {
  const script = buildBrowserVisibilityOverrideScript();
  assert.ok(script.includes("'visible'"));
  assert.ok(script.includes('visibilitychange'));
  assert.ok(script.includes('hasFocus'));
});

test('sanitizeBrowserLayerId matches exact Rust sanitize_browser_layer_id vectors', () => {
  // Identical vectors are asserted in `crates/studio-app/src/obs_model/mod.rs`.
  const cases = [
    ['browser_1797001119943_1', 'browser_1797001119943_1'],
    ['my-overlay_01', 'my-overlay_01'],
    ['layer with spaces', 'layer_with_spaces'],
    ['héllo 世界 🚀 123', 'h_llo______123'],
    ['', 'browser'],
    ['   ', '___'],
    ['../evil/path?a=1&b=2', '___evil_path_a_1_b_2'],
    [
      'abcdefghijklmnopqrstuvwxyz0123456789_ABCDEFGHIJKLMNOPQRST',
      'abcdefghijklmnopqrstuvwxyz0123456789_ABCDEFGHIJK',
    ],
    ['🔥'.repeat(52), '_'.repeat(48)],
  ];
  for (const [input, expected] of cases) {
    assert.equal(sanitizeBrowserLayerId(input), expected, `mismatch for input ${JSON.stringify(input)}`);
  }
});

test('clampBrowserSourceDimensions supports 1080x1920 portrait and enforces bounds', () => {
  assert.deepEqual(clampBrowserSourceDimensions(1080, 1920), { width: 1080, height: 1920 });
  assert.deepEqual(clampBrowserSourceDimensions(1920, 1920), { width: 1920, height: 1920 });
  assert.deepEqual(clampBrowserSourceDimensions(50, 40), { width: 160, height: 90 });
  assert.deepEqual(clampBrowserSourceDimensions(3840, 2160), { width: 1920, height: 1920 });
  assert.deepEqual(clampBrowserSourceDimensions(0, 0), { width: 800, height: 600 });
});

test('buildSceneLayerSignature changes when browser payload.url changes even if sourceKey is unchanged', () => {
  const base = {
    id: 'browser_1',
    kind: 'browser',
    sourceKey: 'https://sociabuzz.com/initial',
    sourceWidth: 1080,
    sourceHeight: 1920,
    cameraFps: 20,
    payload: { url: 'https://sociabuzz.com/initial', muted: false, customCss: '' },
  };
  const updatedPayloadUrl = {
    ...base,
    payload: { url: 'https://sociabuzz.com/updated', muted: false, customCss: '' },
  };
  assert.notEqual(buildSceneLayerSignature(base), buildSceneLayerSignature(updatedPayloadUrl));
});

test('deleteBrowserFrameFiles and cleanupStaleBrowserFrameFiles only delete managed browser frame files', () => {
  const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'ttl-bframes-'));
  try {
    const frameDir = path.join(tmpRoot, 'browser_frames');
    const outsideFile = path.join(tmpRoot, 'keep_me.txt');
    fs.mkdirSync(frameDir, { recursive: true });
    fs.writeFileSync(outsideFile, 'do not touch');

    const expectedNames = browserFrameArtifactFilenames('browser_1');
    assert.deepEqual(expectedNames, [
      'browser_browser_1_0.png',
      'browser_browser_1_1.png',
      'browser_browser_1_latest.png',
      'browser_browser_1_latest.png.tmp',
      'browser_browser_1_debug.log',
    ]);
    for (const name of expectedNames) {
      fs.writeFileSync(path.join(frameDir, name), 'x');
    }
    fs.writeFileSync(path.join(frameDir, 'browser_other_latest.png'), 'keep');
    fs.writeFileSync(path.join(frameDir, 'unrelated.png'), 'keep');

    const removed = deleteBrowserFrameFiles(frameDir, 'browser_1');
    assert.equal(removed.length, 5);
    for (const name of expectedNames) {
      assert.equal(fs.existsSync(path.join(frameDir, name)), false);
    }
    assert.equal(fs.existsSync(path.join(frameDir, 'browser_other_latest.png')), true);
    assert.equal(fs.existsSync(path.join(frameDir, 'unrelated.png')), true);

    // Age sweep (>7 days): deletes stale managed file, keeps fresh managed file and unrelated files
    const staleManaged = path.join(frameDir, 'browser_old_debug.log');
    const freshManaged = path.join(frameDir, 'browser_other_latest.png');
    const staleUnrelated = path.join(frameDir, 'unrelated.png');
    fs.writeFileSync(staleManaged, 'old log');
    const nowMs = Date.now();
    const tenDaysAgo = new Date(nowMs - 10 * 24 * 60 * 60 * 1000);
    fs.utimesSync(staleManaged, tenDaysAgo, tenDaysAgo);
    fs.utimesSync(staleUnrelated, tenDaysAgo, tenDaysAgo);
    assert.equal(isManagedBrowserFrameFile('browser_old_debug.log'), true);
    assert.equal(isManagedBrowserFrameFile('unrelated.png'), false);

    const sweep = cleanupStaleBrowserFrameFiles(frameDir, nowMs);
    assert.deepEqual(sweep.deleted, ['browser_old_debug.log']);
    assert.equal(fs.existsSync(staleManaged), false);
    assert.equal(fs.existsSync(freshManaged), true);
    assert.equal(fs.existsSync(staleUnrelated), true);
    assert.equal(fs.existsSync(outsideFile), true);
  } finally {
    fs.rmSync(tmpRoot, { recursive: true, force: true });
  }
});

test('sanitizeBrowserUserAgent removes Electron and app tokens while preserving real Chrome version', () => {
  const spaced =
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) TikTok LIVE Studio/1.41.2 Chrome/118.0.5993.159 Electron/27.3.11 Safari/537.36';
  assert.equal(
    sanitizeBrowserUserAgent(spaced, 'TikTok LIVE Studio'),
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/118.0.5993.159 Safari/537.36'
  );

  const compact =
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) TikTokLIVEStudio/1.41.2 Chrome/120.0.6099.291 Electron/28.2.5 Safari/537.36';
  assert.equal(
    sanitizeBrowserUserAgent(compact, 'TikTok LIVE Studio'),
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.6099.291 Safari/537.36'
  );

  const customApp =
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 MyCustomApp/2.0.0 Chrome/124.0.0.0 Electron/30.0.1 Safari/537.36';
  assert.equal(
    sanitizeBrowserUserAgent(customApp, 'MyCustomApp'),
    'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/124.0.0.0 Safari/537.36'
  );

  assert.equal(sanitizeBrowserUserAgent(''), '');
});

test('isSolidOpaqueWhiteBgra detects full opaque white flash frames and allows transparent or colored overlays', () => {
  const w = 64;
  const h = 48;
  const solidWhite = Buffer.alloc(w * h * 4, 255);
  assert.equal(isSolidOpaqueWhiteBgra(solidWhite, w, h), true);

  const transparent = Buffer.alloc(w * h * 4, 0);
  assert.equal(isSolidOpaqueWhiteBgra(transparent, w, h), false);

  const alertCard = Buffer.alloc(w * h * 4, 0);
  for (let y = 8; y < 40; y += 1) {
    for (let x = 8; x < 56; x += 1) {
      const idx = (y * w + x) * 4;
      alertCard[idx] = 40;
      alertCard[idx + 1] = 220;
      alertCard[idx + 2] = 60;
      alertCard[idx + 3] = 255;
    }
  }
  assert.equal(isSolidOpaqueWhiteBgra(alertCard, w, h), false);
});

test('redactUrl strips query strings, fragments, and credentials while blocking non-http navigation', () => {
  assert.equal(
    redactUrl('https://saweria.co/overlays/alert?streamKey=secret123&color=red#top'),
    'https://saweria.co/overlays/alert'
  );
  assert.equal(
    redactUrl('https://user:pass@sociabuzz.com/pro/tribe/alert1/v3/6995691430?gifActive=1#hash'),
    'https://sociabuzz.com/pro/tribe/alert1/v3/6995691430'
  );
  assert.equal(
    redactUrl('http://127.0.0.1:8080/widget?token=abc'),
    'http://127.0.0.1:8080/widget'
  );
  assert.equal(redactUrl('file:///C:/Users/secret/key.txt?x=1'), 'file:[redacted]');
  assert.equal(redactUrl('javascript:alert(1)'), 'javascript:[redacted]');
  assert.equal(redactUrl('not a url?secret=1'), '[invalid-url]');
  assert.equal(redactUrl(''), '');

  assert.equal(
    redactInlineUrls(
      'Failed loading https://saweria.co/api?streamKey=SUPERSECRET and http://127.0.0.1:3000/a#frag!'
    ),
    'Failed loading https://saweria.co/api and http://127.0.0.1:3000/a'
  );

  assert.equal(isAllowedBrowserNavigationUrl('https://www.youtube.com/embed/abc?enablejsapi=1'), true);
  assert.equal(isAllowedBrowserNavigationUrl('http://127.0.0.1:8080/overlay'), true);
  assert.equal(isAllowedBrowserNavigationUrl('file:///C:/Windows/win.ini'), false);
  assert.equal(isAllowedBrowserNavigationUrl('javascript:void(0)'), false);
  assert.equal(isAllowedBrowserNavigationUrl('ms-msdt:/id'), false);
});

test('auth.logout stops liveIm, clears defaultSession cookies/storage/caches, and leaves browser-source partition untouched', async () => {
  const createAuthRpcHandlers = require('../app/rpc/auth.js');
  const calls = [];
  let browserPartitionTouched = false;
  const removed = [];
  const state = {
    recentPassportSetCookies: ['sessionid=abc'],
    userRegion: 'ID',
  };
  const handlers = createAuthRpcHandlers({
    BrowserWindow: function MockWin() {},
    QR_ASSURANCE_DOMAINS: [],
    buildAuthStatus: async () => ({ loggedIn: false }),
    generateClientSecret: () => '',
    http: null,
    https: null,
    injectClientSecretIntoQrUrl: (u) => u,
    liveIm: {
      stop: () => calls.push('liveIm.stop'),
    },
    path: require('path'),
    qrStatusPriority: () => 0,
    session: {
      fromPartition: () => {
        browserPartitionTouched = true;
        return {};
      },
      defaultSession: {
        cookies: {
          get: async () => [
            { domain: '.tiktok.com', path: '/', name: 'sessionid' },
            { domain: '.tiktokv.com', path: '/', name: 'sid_tt' },
          ],
          remove: async (url, name) => {
            removed.push({ url, name });
          },
          flushStore: async () => {
            calls.push('flushStore');
          },
        },
        clearStorageData: async (opts) => {
          calls.push(`clearStorageData:${opts.storages.join(',')}`);
        },
        clearAuthCache: async () => {
          calls.push('clearAuthCache');
        },
        clearCache: async () => {
          calls.push('clearCache');
        },
      },
    },
    state,
    syncSessionCookiesAcrossDomains: async () => {},
    ttFetchJson: async () => ({}),
    ttFetchWithMeta: async () => ({}),
  });

  const res = await handlers['auth.logout']();
  assert.deepEqual(res, { loggedIn: false });
  assert.equal(browserPartitionTouched, false);
  assert.deepEqual(removed, [
    { url: 'https://tiktok.com/', name: 'sessionid' },
    { url: 'https://tiktokv.com/', name: 'sid_tt' },
  ]);
  assert.equal(calls[0], 'liveIm.stop');
  assert.ok(calls.some((c) => c.startsWith('clearStorageData:') && c.includes('cookies') && c.includes('localstorage')));
  assert.ok(calls.includes('clearAuthCache'));
  assert.ok(calls.includes('clearCache'));
  assert.ok(calls.includes('flushStore'));
  assert.deepEqual(state.recentPassportSetCookies, []);
  assert.equal(state.userRegion, '');
});
