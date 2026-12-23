#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-238: 다시 켜기를 기다리는 동안(최대 DRAIN 초)은 새 일을 꺼내지 않는다.  python3 tests/restart_drain_test.py"""
import os, sys, tempfile, time
os.environ.setdefault("PLOP_RAM_GATE", "0")
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import store, worker  # noqa: E402

w = worker.Worker(store.Store(os.path.join(tempfile.mkdtemp(prefix="plopdrain"), "t.db")), "http://127.0.0.1:1")
assert not w.draining()
w.restart_wanted, w.restart_since = 7, time.time()
assert w.draining(), "다시 켜기를 기다리는 동안은 새 일을 꺼내지 않아야 함"
w.restart_since = time.time() - w.DRAIN - 1
assert not w.draining(), "DRAIN 이 지나면 다시 일을 꺼내야 함"
w.restart_wanted = None
assert not w.draining()
print("다시 켜기 기다림 시험 통과")
