-- Bookings and the outbox (module 14).

create table bookings (
    id              uuid primary key,
    session_id      uuid not null references sessions (id),
    quantity        integer not null check (quantity > 0),
    status          text not null check (status in ('pending', 'paid', 'issued', 'expired', 'cancelled')),
    total_cents     bigint not null check (total_cents >= 0),
    expires_at      timestamptz,
    -- The same client request twice must not book twice (module 12).
    idempotency_key text unique,
    created_at      timestamptz not null default now()
);

create index bookings_pending_idx on bookings (expires_at) where status = 'pending';

-- Events written in the same transaction as the change they describe, and
-- published to the bus afterwards (transactional outbox, module 14).
create table outbox (
    id           uuid primary key,
    subject      text not null,
    payload      jsonb not null,
    created_at   timestamptz not null default now(),
    published_at timestamptz
);

create index outbox_unpublished_idx on outbox (created_at) where published_at is null;
