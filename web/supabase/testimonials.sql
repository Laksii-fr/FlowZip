-- What people say about FlowZip. Run it once, in Supabase's SQL Editor.
--
-- Anyone may send one, and it waits until you tick "approved" in the Table Editor. The website has only
-- the public (publishable) key: with that nothing can be read but what is approved, and nothing changed.

create table if not exists public.testimonials (
  id bigint generated always as identity primary key,
  name text not null check (char_length(btrim(name)) between 2 and 60),
  about text check (char_length(about) <= 80),
  message text not null check (char_length(btrim(message)) between 20 and 600),
  approved boolean not null default false,
  created_at timestamptz not null default now()
);

alter table public.testimonials enable row level security;

revoke all on public.testimonials from anon, authenticated;
grant insert (name, about, message) on public.testimonials to anon;
grant select (id, name, about, message, created_at) on public.testimonials to anon;

drop policy if exists "Anyone may send one" on public.testimonials;
create policy "Anyone may send one" on public.testimonials for insert to anon with check (not approved);
drop policy if exists "Those approved are public" on public.testimonials;
create policy "Those approved are public" on public.testimonials for select to anon using (approved);

-- No more than twenty an hour, from everyone together: a flood ends here.
create schema if not exists private;
create or replace function private.slow_down() returns trigger language plpgsql security definer set search_path = '' as $$
begin
  if (select count(*) from public.testimonials where created_at > now() - interval '1 hour') >= 20 then
    raise exception 'too many' using errcode = 'P0001';
  end if;
  return new;
end $$;
drop trigger if exists slow_down on public.testimonials;
create trigger slow_down before insert on public.testimonials for each row execute function private.slow_down();
