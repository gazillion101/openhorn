#!/bin/bash
cd "$(dirname "$0")/.."
while pgrep -f "cone/fit.py 70" >/dev/null; do sleep 10; done
cp cone/fit_result.json cone/fit_result_v3.json
.venv/bin/python -W ignore cone/fit.py 70 > cone/fit4.log 2>&1
cp cone/fit_result.json cone/fit_result_v4.json
