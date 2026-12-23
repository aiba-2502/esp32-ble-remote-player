#pragma once

#include <stdint.h>

// リモコンの接続と入力から、鳴らすかどうかだけを決める。PC 上でテストできる
// よう Arduino に依存しない。時刻は millis() の値を受け取る。
class PressTrigger {
 public:
  enum class Result { None, Play, AlreadyPlayed };

  explicit PressTrigger(uint32_t wakeGuardMs) : wakeGuardMs_(wakeGuardMs) {}

  // 長く眠ったリモコンは起こした押下を送らないので、再接続を押下とみなす。
  // 最初の接続は、押さなくても起きていた可能性があるので鳴らさない。
  bool connected(uint32_t now) {
    if (!connectedBefore_) {
      connectedBefore_ = true;
      return false;
    }
    wakePlayed_   = true;
    wakePlayedAt_ = now;
    return true;
  }

  // 押したまま切れると離したレポートが届かない。次の押下を見落とさないよう戻す。
  void disconnected() { lastPressed_ = false; }

  Result report(bool pressed, uint32_t now) {
    bool newPress = pressed && !lastPressed_;
    lastPressed_  = pressed;
    if (!newPress) return Result::None;

    // 起こした押下が再接続の後に届いた時の二重発火を防ぐ。
    if (wakePlayed_ && now - wakePlayedAt_ < wakeGuardMs_) {
      return Result::AlreadyPlayed;
    }
    wakePlayed_ = false;
    return Result::Play;
  }

 private:
  uint32_t wakeGuardMs_;
  uint32_t wakePlayedAt_    = 0;
  bool     wakePlayed_      = false;
  bool     connectedBefore_ = false;
  bool     lastPressed_     = false;
};
