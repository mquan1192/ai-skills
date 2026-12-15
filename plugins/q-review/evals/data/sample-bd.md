# SampleApp member registration: high-level design

Version 1.0 · 2026-03-02 · Status: final

## 1. Overview

SampleApp lets a visitor create a member account. This document describes the registration function. The detailed designs are in `sample-dd.md` (DD-01 to DD-03).

## 2. Requirements

| ID | Requirement |
|---|---|
| REQ-001 | A visitor registers with an e-mail address, a password, a display name and a date of birth. |
| REQ-002 | The password has at least 8 characters, with letters and digits. |
| REQ-003 | A registration with an e-mail address that already exists is rejected with message MSG-012. |
| REQ-004 | A confirmation e-mail is sent after registration. The account becomes active only after the user opens the link in that e-mail. |
| REQ-005 | The registration page shall load quickly. |
| REQ-006 | The registration API returns HTTP 201 when the account is created. |

## 3. Functions

| Function | Name | Requirements | Detailed design |
|---|---|---|---|
| FN-01 | Registration form | REQ-001, REQ-002, REQ-005 | DD-01 |
| FN-02 | Registration API | REQ-001, REQ-002, REQ-003, REQ-006 | DD-02 |
| FN-03 | Confirmation mail | REQ-004 | DD-03 |

## 4. Screen and data items

### 4.1 Registration form items

| Item | Required | Rule |
|---|---|---|
| E-mail | yes | valid address format, up to 254 characters |
| Password | yes | at least 8 characters, letters and digits |
| Display name | yes | 1 to 50 characters |
| Date of birth | yes | format `YYYY-MM-DD`, a real date in the past; otherwise MSG-014 |

### 4.2 Messages

| ID | Text |
|---|---|
| MSG-011 | The e-mail address is not valid. |
| MSG-012 | This e-mail address is already registered. |
| MSG-013 | The password is too weak. |
| MSG-014 | The date of birth is not valid. |

## 5. Data

| Table | Columns |
|---|---|
| users | id, email (unique), password_hash, display_name, birth_date, status |
| profiles | user_id, created_at |

A registration writes one row to `users` and one row to `profiles`. Both rows exist or neither does.
