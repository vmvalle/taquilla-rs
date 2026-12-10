package dev.taquilla.catalog;

import java.sql.Array;
import java.time.Instant;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;

import org.springframework.boot.SpringApplication;
import org.springframework.boot.autoconfigure.SpringBootApplication;
import org.springframework.http.ResponseEntity;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.PathVariable;
import org.springframework.web.bind.annotation.RequestParam;
import org.springframework.web.bind.annotation.RestController;

import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;

/**
 * The two read endpoints of the Rust catalog ({@code GET /shows} and
 * {@code GET /shows/{id}}), with the same SQL: a count, a page of shows and
 * their sessions, whose JSON layout is parsed like Rust parses it into
 * {@code Capacity}.
 */
@SpringBootApplication
public class CatalogApplication {

    public static void main(String[] args) {
        SpringApplication.run(CatalogApplication.class, args);
    }

    record ShowDto(UUID id, String title, String kind, String city, String venue, String description,
                   int sessionCount, Instant firstSession) {}

    record SessionDto(UUID id, Instant startsAt, int available, long price, JsonNode capacity) {}

    record ShowDetail(UUID id, String title, String kind, String city, String venue, String description,
                      List<SessionDto> sessions) {}

    record Page<T>(List<T> items, int page, int size, long total) {}

    record ShowRow(UUID id, String title, String kind, String city, String venue, String description) {}

    record SessionRow(UUID id, UUID showId, Instant startsAt, long priceCents, JsonNode layout, int capacity) {}

    @RestController
    static class Shows {
        private final JdbcTemplate jdbc;
        private final ObjectMapper json;

        Shows(JdbcTemplate jdbc, ObjectMapper json) {
            this.jdbc = jdbc;
            this.json = json;
        }

        @GetMapping("/health")
        String health() {
            return "ok";
        }

        @GetMapping("/shows")
        Page<ShowDto> list(@RequestParam(required = false) String kind,
                           @RequestParam(required = false) String city,
                           @RequestParam(required = false) String q,
                           @RequestParam(defaultValue = "0") int page,
                           @RequestParam(defaultValue = "20") int size) {
            size = Math.clamp(size, 1, 100);
            String cityKey = key(city);
            String text = key(q);
            String where = """
                    where (?::text is null or kind = ?)
                      and (?::text is null or city_key = ?)
                      and (?::text is null or strpos(title_key, ?) > 0)""";
            Object[] filter = {kind, kind, cityKey, cityKey, text, text};
            Long total = jdbc.queryForObject("select count(*) from shows " + where, Long.class, filter);
            List<ShowRow> rows = jdbc.query(
                    "select id, title, kind, city, venue, description from shows " + where
                            + " order by seq limit ? offset ?",
                    (rs, n) -> new ShowRow(rs.getObject("id", UUID.class), rs.getString("title"),
                            rs.getString("kind"), rs.getString("city"), rs.getString("venue"),
                            rs.getString("description")),
                    kind, kind, cityKey, cityKey, text, text, size, (long) page * size);
            Map<UUID, List<SessionRow>> sessions = sessionsOf(rows);
            List<ShowDto> items = new ArrayList<>(rows.size());
            for (ShowRow row : rows) {
                List<SessionRow> own = sessions.getOrDefault(row.id(), List.of());
                Instant first = own.stream().map(SessionRow::startsAt).min(Instant::compareTo).orElse(null);
                items.add(new ShowDto(row.id(), row.title(), row.kind(), row.city(), row.venue(),
                        row.description(), own.size(), first));
            }
            return new Page<>(items, page, size, total == null ? 0 : total);
        }

        @GetMapping("/shows/{id}")
        ResponseEntity<ShowDetail> detail(@PathVariable UUID id) {
            List<ShowRow> rows = jdbc.query(
                    "select id, title, kind, city, venue, description from shows where id = ?",
                    (rs, n) -> new ShowRow(rs.getObject("id", UUID.class), rs.getString("title"),
                            rs.getString("kind"), rs.getString("city"), rs.getString("venue"),
                            rs.getString("description")),
                    id);
            if (rows.isEmpty()) {
                return ResponseEntity.notFound().build();
            }
            ShowRow row = rows.getFirst();
            List<SessionDto> sessions = sessionsOf(rows).getOrDefault(id, List.of()).stream()
                    .map(s -> new SessionDto(s.id(), s.startsAt(), s.capacity(), s.priceCents(), s.layout()))
                    .toList();
            return ResponseEntity.ok(new ShowDetail(row.id(), row.title(), row.kind(), row.city(),
                    row.venue(), row.description(), sessions));
        }

        private Map<UUID, List<SessionRow>> sessionsOf(List<ShowRow> rows) {
            Map<UUID, List<SessionRow>> byShow = new HashMap<>();
            if (rows.isEmpty()) {
                return byShow;
            }
            UUID[] ids = rows.stream().map(ShowRow::id).toArray(UUID[]::new);
            jdbc.query(connection -> {
                var statement = connection.prepareStatement("""
                        select id, show_id, starts_at, price_cents, layout::text as layout, capacity
                        from sessions where show_id = any(?) order by starts_at, id""");
                Array array = connection.createArrayOf("uuid", ids);
                statement.setArray(1, array);
                return statement;
            }, rs -> {
                SessionRow session = new SessionRow(rs.getObject("id", UUID.class),
                        rs.getObject("show_id", UUID.class),
                        rs.getTimestamp("starts_at").toInstant(), rs.getLong("price_cents"),
                        json.readTree(rs.getString("layout")), rs.getInt("capacity"));
                byShow.computeIfAbsent(session.showId(), k -> new ArrayList<>()).add(session);
            });
            return byShow;
        }

        private static String key(String value) {
            if (value == null || value.isBlank()) {
                return null;
            }
            return value.strip().toLowerCase(Locale.ROOT);
        }
    }
}
