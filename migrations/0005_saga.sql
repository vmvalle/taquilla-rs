-- Module 15: the services of the sale saga.
--
-- Every service shares this database to keep the course simple, but each
-- one only touches its own tables. In production each would have its own
-- database, and the events would be the only link between them.

-- payments: one charge per booking. The primary key is the second line of
-- idempotency: two different events about the same booking charge once.
create table charges (
    booking_id   uuid primary key,
    amount_cents bigint not null check (amount_cents >= 0),
    status       text not null check (status in ('confirmed', 'rejected', 'refunded')),
    charged_at   timestamptz not null default now(),
    refunded_at  timestamptz
);

-- tickets: one row per ticket. `position` numbers the tickets of a booking,
-- so issuing the same booking twice inserts nothing the second time.
create table tickets (
    id         uuid primary key,
    booking_id uuid not null,
    session_id uuid not null,
    position   integer not null check (position > 0),
    issued_at  timestamptz not null default now(),
    used_at    timestamptz,
    unique (booking_id, position)
);

create index tickets_session_idx on tickets (session_id);

-- notifications: what would have been sent to the buyer. No personal data:
-- the booking id is enough to find the buyer in the service that owns them.
create table notifications (
    id         bigint generated always as identity primary key,
    booking_id uuid not null,
    kind       text not null,
    message    text not null,
    created_at timestamptz not null default now()
);
