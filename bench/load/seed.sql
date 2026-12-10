-- Benchmark data for chapter 17: 2,000 shows in 8 cities, 3 sessions each.
-- Run on an empty `bench` database after the migrations (start the catalog
-- once with DATABASE_URL pointing at it).
insert into shows (id, title, kind, city, venue, description, title_key, city_key)
select
    md5('show' || i)::uuid,
    w.word || ' de ' || w2.word || ' ' || i,
    (array['concert', 'sports', 'cinema'])[1 + i % 3],
    c.city,
    'Sala ' || i,
    case when i % 2 = 0 then 'Descripción del espectáculo ' || i end,
    lower(w.word || ' de ' || w2.word || ' ' || i),
    lower(c.city)
from generate_series(1, 2000) as i
cross join lateral (select (array['Noche', 'Rock', 'Jazz', 'Derbi', 'Festival', 'Estreno',
                                  'Gira', 'Final', 'Clásico', 'Acústico', 'Maratón', 'Copa'])[1 + i % 12] as word) w
cross join lateral (select (array['noche', 'rock', 'jazz', 'derbi', 'festival', 'estreno',
                                  'gira', 'final', 'clásico', 'acústico', 'maratón', 'copa'])[1 + (i / 12) % 12] as word) w2
cross join lateral (select (array['Madrid', 'Barcelona', 'Sevilla', 'Valencia', 'Bilbao', 'Málaga',
                                  'Zaragoza', 'Valladolid'])[1 + i % 8] as city) c
order by i;

insert into sessions (id, show_id, starts_at, layout, capacity, price_cents)
select
    md5('session' || i || '-' || s)::uuid,
    md5('show' || i)::uuid,
    timestamptz '2027-01-01 20:00:00+00' + (i || ' hours')::interval + (s || ' days')::interval,
    jsonb_build_object('type', 'zones', 'layout', jsonb_build_array(
        jsonb_build_object('name', 'floor', 'capacity', 400, 'price', 3000 + s * 500),
        jsonb_build_object('name', 'balcony', 'capacity', 100, 'price', 5000 + s * 500))),
    500,
    3000 + s * 500
from generate_series(1, 2000) as i, generate_series(1, 3) as s;

-- One session with a known capacity for the "accepted = capacity" check.
insert into shows (id, title, kind, city, venue, title_key, city_key)
values ('00000000-0000-4000-8000-00000000b017', 'Apertura de venta', 'concert', 'Madrid', 'Estadio',
        'apertura de venta', 'madrid');
insert into sessions (id, show_id, starts_at, layout, capacity, price_cents)
values ('00000000-0000-4000-8000-00000000a017', '00000000-0000-4000-8000-00000000b017',
        '2027-06-01 20:00:00+00', '{"type": "general", "layout": {"capacity": 1000}}', 1000, 4000);

-- Booking's own copy of every session (in production it arrives with the
-- `ShowPublished` event; here the seed writes it directly).
insert into inventory (session_id, kind, capacity, price_cents)
select s.id, sh.kind, s.capacity, s.price_cents
from sessions s join shows sh on sh.id = s.show_id;

analyze;
