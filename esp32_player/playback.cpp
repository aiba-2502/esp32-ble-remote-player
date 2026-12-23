#include "playback.h"

#include "app_config.h"
#include "sound.h"

#include "BluetoothA2DPSource.h"

#include <Arduino.h>
#include <atomic>
#include <math.h>

namespace {

// 押下を受けるタスクは要求を出すだけにし、再生位置は音声タスクだけが変更する。
// 両方から書き換えると、押下による巻き戻しが音声側の書き込みで消える。
std::atomic<bool> playRequested{false};
std::atomic<bool> playing{false};
std::atomic<bool> pressPending{false};

static_assert(SOUND_SAMPLE_RATE % KEEPALIVE_HZ == 0,
              "1 周期がサンプル数で割り切れないと波形の継ぎ目でノイズが出る");

}  // namespace

void printPlaybackInfo() {
  Serial.printf("音源 %lu フレーム / 約 %.1f 秒\n",
                static_cast<unsigned long>(SOUND_FRAMES),
                SOUND_FRAMES / static_cast<float>(SOUND_SAMPLE_RATE));
}

void triggerPlayback() {
  playRequested = true;
  pressPending  = true;
}

int32_t getFrames(Frame* frame, int32_t frameCount) {
  static const uint32_t period   = SOUND_SAMPLE_RATE / KEEPALIVE_HZ;
  static uint32_t       phase    = 0;
  static uint32_t       position = SOUND_FRAMES;

  if (playRequested.exchange(false)) position = 0;

  for (int32_t i = 0; i < frameCount; i++) {
    int16_t value;
    if (position < SOUND_FRAMES) {
      value = soundData[position++];
    } else {
      value = KEEPALIVE_AMPLITUDE * sinf(2.0f * PI * phase / period);
      phase = (phase + 1) % period;
    }
    frame[i].channel1 = value;
    frame[i].channel2 = value;
  }
  playing = position < SOUND_FRAMES;
  return frameCount;
}

bool isPlaybackActive() {
  return playRequested || playing;
}

bool consumePlaybackRequest() {
  return pressPending.exchange(false);
}
