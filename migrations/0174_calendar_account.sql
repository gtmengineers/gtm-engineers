-- Which sign-in a calendar was last read through: only a new sign-in can mean another account, so bookings from before
-- the 90 days read each time are never dropped just because the recent ones were deleted.
alter table calendar_reads add column if not exists via text;
