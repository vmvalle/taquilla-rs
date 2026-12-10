-- Booking owns what it sells (1.2.0).
--
-- Until now booking counted sold places in `sessions.sold`, a column of the
-- catalog's table, and read `shows.kind` to price them. Now booking keeps its
-- own copy of each session in `inventory`, filled from the catalog's
-- `ShowPublished` events, and the catalog's tables are the catalog's alone.

create table inventory (
    session_id  uuid primary key,
    -- Kind of the show, for the pricing policy.
    kind        text not null check (kind in ('concert', 'sports', 'cinema')),
    capacity    integer not null check (capacity >= 0),
    sold        integer not null default 0,
    -- Base price of a ticket.
    price_cents bigint not null check (price_cents >= 0),
    -- For optimistic locking (module 12).
    version     bigint not null default 0,
    -- Safety net: the database refuses to oversell even if the code is wrong.
    constraint inventory_sold_within_capacity check (sold >= 0 and sold <= capacity)
);

-- One-off copy of the sessions that already exist, with the places already
-- sold. From now on, new sessions arrive as events. This is the only time
-- booking reads the catalog's tables.
insert into inventory (session_id, kind, capacity, sold, price_cents, version)
select s.id, sh.kind, s.capacity, s.sold, s.price_cents, s.version
  from sessions s
  join shows sh on sh.id = s.show_id;

-- A booking now points at booking's own inventory, not at the catalog.
alter table bookings drop constraint bookings_session_id_fkey;
alter table bookings
    add constraint bookings_session_id_fkey
    foreign key (session_id) references inventory (session_id);

-- The catalog no longer counts sales.
alter table sessions drop constraint sold_within_capacity;
alter table sessions drop column sold, drop column version;
