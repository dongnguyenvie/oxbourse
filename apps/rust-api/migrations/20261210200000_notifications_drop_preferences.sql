-- The push toggles went with the chat push path (OXB-14.45): nothing sends a push, so there is
-- nothing to switch off. Exchange pushes will bring their own types and preferences.
DROP TABLE "notification_preferences";
