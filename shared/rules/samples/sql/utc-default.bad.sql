CREATE TABLE parcel (
  id bigint PRIMARY KEY,
  created_at timestamp with time zone DEFAULT timezone('utc'::text, now()) NOT NULL, -- flagged
  updated_at timestamptz NOT NULL DEFAULT (now() AT TIME ZONE 'utc'), -- flagged
  sent_at timestamptz(3) default (current_timestamp at time zone 'UTC') -- flagged
);
