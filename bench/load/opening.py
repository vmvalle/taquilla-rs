#!/usr/bin/env python3
"""Ticket-sale opening against the gateway (chapter 17).

Many buyers at once ask for the same session; every request carries its own
idempotency key. With a known capacity, the accepted bookings must be
*exactly* capacity / quantity: not one more (overselling), not one less.

    python3 bench/load/opening.py --requests 3000 --workers 64
    python3 bench/load/opening.py --session <id> --requests 500   # any other session

Standard library only. It measures correctness under contention, not peak
throughput: for that, use oha on a read endpoint.
"""

import argparse
import http.client
import json
import statistics
import threading
import time
import uuid
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

SESSION = "00000000-0000-4000-8000-00000000a017"

local = threading.local()


def book(host: str, port: int, session: str, quantity: int) -> tuple[int, float]:
    if not hasattr(local, "conn"):
        local.conn = http.client.HTTPConnection(host, port, timeout=10)
    body = json.dumps({"session_id": session, "quantity": quantity})
    headers = {"content-type": "application/json", "idempotency-key": str(uuid.uuid4())}
    started = time.perf_counter()
    local.conn.request("POST", "/bookings", body, headers)
    response = local.conn.getresponse()
    response.read()
    return response.status, time.perf_counter() - started


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument("--requests", type=int, default=3000)
    parser.add_argument("--workers", type=int, default=64)
    parser.add_argument("--quantity", type=int, default=2)
    parser.add_argument("--session", default=SESSION, help="session to buy (default: the one of bench/load/seed.sql)")
    args = parser.parse_args()

    started = time.perf_counter()
    with ThreadPoolExecutor(args.workers) as pool:
        results = list(pool.map(lambda _: book(args.host, args.port, args.session, args.quantity), range(args.requests)))
    elapsed = time.perf_counter() - started

    codes = Counter(code for code, _ in results)
    latencies = sorted(seconds * 1000 for _, seconds in results)
    quantiles = statistics.quantiles(latencies, n=100)
    print(f"requests: {args.requests} in {elapsed:.1f} s ({args.requests / elapsed:.0f}/s)")
    print(f"status codes: {dict(sorted(codes.items()))}")
    print(f"latency ms: p50 {quantiles[49]:.1f} · p95 {quantiles[94]:.1f} · p99 {quantiles[98]:.1f}")
    print(f"accepted: {codes[201]} bookings x {args.quantity} = {codes[201] * args.quantity} places")


if __name__ == "__main__":
    main()
