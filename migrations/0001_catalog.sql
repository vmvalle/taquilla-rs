-- Catalog: shows and their sessions.

create table shows (
    id          uuid primary key,
    -- Insertion order, so listings are stable without relying on timestamps.
    seq         bigint generated always as identity unique,
    title       text not null check (btrim(title) <> ''),
    kind        text not null check (kind in ('concert', 'sports', 'cinema')),
    city        text not null check (btrim(city) <> ''),
    venue       text not null,
    description text,
    -- Lowercased copies for case-insensitive search. Computed by the
    -- application with Rust's `to_lowercase`, so the database collation
    -- (often "C" in containers, which only lowercases ASCII) does not matter.
    title_key   text not null,
    city_key    text not null,
    created_at  timestamptz not null default now()
);

create index shows_city_key_idx on shows (city_key);

create table sessions (
    id         uuid primary key,
    show_id    uuid not null references shows (id) on delete cascade,
    starts_at  timestamptz not null,
    -- The domain `Capacity` (general, zones or seats) as JSON.
    layout     jsonb not null,
    capacity   integer not null check (capacity >= 0),
    sold       integer not null default 0,
    -- For optimistic locking in module 12.
    version    bigint not null default 0,
    -- Safety net: the database refuses to oversell even if the code is wrong.
    constraint sold_within_capacity check (sold >= 0 and sold <= capacity)
);

create index sessions_show_idx on sessions (show_id, starts_at);
