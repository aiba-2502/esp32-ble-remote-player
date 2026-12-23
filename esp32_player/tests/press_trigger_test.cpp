// PC 上で動かすテスト。Arduino は tests/ をコンパイルしない。
#undef NDEBUG
#include "../press_trigger.h"

#include <assert.h>
#include <stdio.h>

using Result = PressTrigger::Result;

int main() {
  {  // 押した瞬間だけ鳴らす
    PressTrigger trigger(1000);
    assert(!trigger.connected(0));
    assert(trigger.report(true, 10) == Result::Play);
    assert(trigger.report(true, 20) == Result::None);
    assert(trigger.report(false, 30) == Result::None);
    assert(trigger.report(true, 40) == Result::Play);
  }
  {  // 再接続で鳴らし、直後に届いた押下では鳴らさない
    PressTrigger trigger(1000);
    assert(!trigger.connected(0));
    trigger.disconnected();
    assert(trigger.connected(5000));
    assert(trigger.report(true, 5300) == Result::AlreadyPlayed);
    assert(trigger.report(false, 5400) == Result::None);
    assert(trigger.report(true, 6000) == Result::Play);
  }
  {  // 押したまま切れても、次の押下を見落とさない
    PressTrigger trigger(1000);
    trigger.connected(0);
    assert(trigger.report(true, 10) == Result::Play);
    trigger.disconnected();
    trigger.connected(5000);
    assert(trigger.report(true, 7000) == Result::Play);
  }
  {  // millis() が一周しても判定が変わらない
    PressTrigger trigger(1000);
    trigger.connected(0);
    trigger.disconnected();
    trigger.connected(UINT32_MAX - 100);
    assert(trigger.report(true, 200) == Result::AlreadyPlayed);
    trigger.report(false, 300);
    assert(trigger.report(true, 2000) == Result::Play);
  }
  puts("ok");
}
