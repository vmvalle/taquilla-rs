#!/bin/bash
# Ticket-sale opening through the gateway, checked against the database
# (chapter 17). Needs the `bench` database (see seed.sql) and release builds:
#
#   cargo build --release -p taquilla-booking -p taquilla-gateway
#   bench/load/opening.sh 1000 1 100     # 1,000 buyers of 1 ticket, 100 places
#   bench/load/opening.sh 3000 2 1000    # 3,000 buyers of 2 tickets, 1,000 places
#
# BOOKING_STRATEGY=pessimistic|optimistic|atomic chooses the strategy of chapter 12.
set -euo pipefail
cd "$(dirname "$0")/../.."
requests=${1:-3000}; quantity=${2:-2}; capacity=${3:-1000}
session=00000000-0000-4000-8000-00000000a017
sql() { docker compose exec -T postgres psql -U taquilla -d bench -tAc "$1"; }

sql "delete from bookings where session_id = '$session';
     update inventory set sold = 0, capacity = $capacity where session_id = '$session';
     update sessions set capacity = $capacity,
       layout = '{\"type\": \"general\", \"layout\": {\"capacity\": $capacity}}'
     where id = '$session'" >/dev/null

export DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/bench RUST_LOG=warn
BOOKING_ADDR=127.0.0.1:50051 ADMIN_ADDR=127.0.0.1:9091 target/release/taquilla-booking &
booking=$!
GATEWAY_ADDR=127.0.0.1:8080 BOOKING_URL=http://127.0.0.1:50051 target/release/taquilla-gateway &
gateway=$!
trap 'kill $gateway $booking 2>/dev/null' EXIT
until curl -sf localhost:9091/ready >/dev/null && curl -sf localhost:8080/ready >/dev/null; do sleep 0.1; done

python3 bench/load/opening.py --requests "$requests" --workers 64 --quantity "$quantity"
echo "database: sold=$(sql "select sold from inventory where session_id = '$session'") capacity=$capacity" \
     "bookings=$(sql "select count(*) from bookings where session_id = '$session'")"
