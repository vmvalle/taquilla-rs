-- Module 14: event delivery.

-- Stable publication order. Rows written in one transaction share the same
-- `created_at` (it is the transaction's start time), so it cannot order them.
alter table outbox add column seq bigint generated always as identity;
drop index outbox_unpublished_idx;
create index outbox_unpublished_idx on outbox (seq) where published_at is null;

-- Events each consumer has already applied: the basis of idempotency.
-- Delivery is at least once, so the same event may arrive twice.
create table processed_events (
    consumer     text not null,
    event_id     uuid not null,
    processed_at timestamptz not null default now(),
    primary key (consumer, event_id)
);
