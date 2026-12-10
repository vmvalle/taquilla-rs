-- Base price of a ticket for each session (module 12 prices bookings).
-- A new migration, never an edit of 0001: databases that already applied
-- 0001 get the column here.

alter table sessions
    add column price_cents bigint not null default 0 check (price_cents >= 0);
