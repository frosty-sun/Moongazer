// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Capybara_sea

//! The miHoYo BBS account the toolbox signs in with, its roles and what its
//! sign-ins did. The tokens are credentials: only the app reads them, they
//! never go into a log, and the page gets the account without them.

use anyhow::Result;
use rusqlite::{OptionalExtension, Transaction, params};

use super::Db;

pub(super) fn create_hoyolab(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "
        CREATE TABLE hoyolab_accounts (
            -- The account's mid: it tells accounts apart.
            mid TEXT PRIMARY KEY,
            aid TEXT NOT NULL,
            stoken TEXT NOT NULL,
            ltoken TEXT NOT NULL,
            -- Empty until exchanged from the stoken, the first time it is needed.
            cookie_token TEXT NOT NULL,
            nickname TEXT NOT NULL,
            -- The role the toolbox works on; NULL until one is chosen.
            selected_uid TEXT,
            -- Unix milliseconds: when the account last signed in.
            logged_in_at INTEGER NOT NULL
        );
        CREATE TABLE hoyolab_roles (
            mid TEXT NOT NULL,
            game_uid TEXT NOT NULL,
            region TEXT NOT NULL,
            nickname TEXT NOT NULL,
            level INTEGER NOT NULL,
            region_name TEXT NOT NULL,
            is_chosen INTEGER NOT NULL,
            game_biz TEXT NOT NULL,
            PRIMARY KEY (mid, game_uid)
        );
        -- Per account and role, what the server last said about its sign-ins.
        CREATE TABLE hoyolab_signins (
            mid TEXT NOT NULL,
            game_uid TEXT NOT NULL,
            -- The server's own date, as it writes it.
            day TEXT NOT NULL,
            total_days INTEGER NOT NULL,
            -- Unix milliseconds: when the server last said so.
            checked_at INTEGER NOT NULL,
            PRIMARY KEY (mid, game_uid)
        );
        ",
    )?;
    Ok(())
}

/// One of the account's Genshin roles as the BBS lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Role {
    pub game_uid: String,
    pub region: String,
    pub nickname: String,
    pub level: i64,
    pub region_name: String,
    /// The BBS app shows this one first.
    pub is_chosen: bool,
    pub game_biz: String,
}

/// A signed-in account. Not `Debug`: its tokens must not be printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    pub mid: String,
    pub aid: String,
    pub stoken: String,
    pub ltoken: String,
    pub cookie_token: String,
    pub nickname: String,
    pub roles: Vec<Role>,
    pub selected_uid: Option<String>,
    pub logged_in_at: i64,
}

/// What the server last said about a role's sign-ins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SigninRecord {
    pub game_uid: String,
    /// The day the server said was signed, when it said the role signed.
    pub day: String,
    pub total_days: i64,
    pub checked_at: i64,
}

const ACCOUNT_COLUMNS: &str = "mid, aid, stoken, ltoken, cookie_token, nickname, selected_uid, \
                               logged_in_at";

fn account(row: &rusqlite::Row<'_>) -> rusqlite::Result<Account> {
    Ok(Account {
        mid: row.get(0)?,
        aid: row.get(1)?,
        stoken: row.get(2)?,
        ltoken: row.get(3)?,
        cookie_token: row.get(4)?,
        nickname: row.get(5)?,
        roles: Vec::new(),
        selected_uid: row.get(6)?,
        logged_in_at: row.get(7)?,
    })
}

fn role(row: &rusqlite::Row<'_>) -> rusqlite::Result<Role> {
    Ok(Role {
        game_uid: row.get(0)?,
        region: row.get(1)?,
        nickname: row.get(2)?,
        level: row.get(3)?,
        region_name: row.get(4)?,
        is_chosen: row.get(5)?,
        game_biz: row.get(6)?,
    })
}

impl Db {
    /// Every saved account with its roles, oldest sign-in first.
    pub fn hoyolab_accounts(&self) -> Result<Vec<Account>> {
        let mut accounts = Vec::new();
        {
            let mut select = self.conn.prepare(&format!(
                "SELECT {ACCOUNT_COLUMNS} FROM hoyolab_accounts \
                                   ORDER BY logged_in_at, mid"
            ))?;
            let rows = select.query_map([], account)?;
            accounts.extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        let mut select = self.conn.prepare(
            "SELECT game_uid, region, nickname, level, region_name, is_chosen, game_biz
             FROM hoyolab_roles WHERE mid = ?1",
        )?;
        for account in &mut accounts {
            let rows = select.query_map([&account.mid], role)?;
            account
                .roles
                .extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        Ok(accounts)
    }

    /// The saved account `mid`, with its roles; `None` when there is none.
    pub fn hoyolab_account(&self, mid: &str) -> Result<Option<Account>> {
        let Some(mut account) = self
            .conn
            .query_row(
                &format!("SELECT {ACCOUNT_COLUMNS} FROM hoyolab_accounts WHERE mid = ?1"),
                [mid],
                account,
            )
            .optional()?
        else {
            return Ok(None);
        };
        let mut select = self.conn.prepare(
            "SELECT game_uid, region, nickname, level, region_name, is_chosen, game_biz
             FROM hoyolab_roles WHERE mid = ?1",
        )?;
        let rows = select.query_map([mid], role)?;
        account.roles = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Some(account))
    }

    /// Saves the account, replacing its roles; an account with the same mid
    /// is replaced, keeping its sign-in records.
    pub fn save_hoyolab_account(&mut self, account: &Account) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO hoyolab_accounts (mid, aid, stoken, ltoken, cookie_token, nickname,
                 selected_uid, logged_in_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (mid) DO UPDATE SET aid = excluded.aid, stoken = excluded.stoken,
                 ltoken = excluded.ltoken, cookie_token = excluded.cookie_token,
                 nickname = excluded.nickname, selected_uid = excluded.selected_uid,
                 logged_in_at = excluded.logged_in_at",
            params![
                account.mid,
                account.aid,
                account.stoken,
                account.ltoken,
                account.cookie_token,
                account.nickname,
                account.selected_uid,
                account.logged_in_at,
            ],
        )?;
        tx.execute("DELETE FROM hoyolab_roles WHERE mid = ?1", [&account.mid])?;
        for role in &account.roles {
            tx.execute(
                "INSERT INTO hoyolab_roles (mid, game_uid, region, nickname, level, region_name,
                     is_chosen, game_biz)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    account.mid,
                    role.game_uid,
                    role.region,
                    role.nickname,
                    role.level,
                    role.region_name,
                    role.is_chosen,
                    role.game_biz,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The role the toolbox works on; `None` clears it (it is gone).
    pub fn set_hoyolab_selected_uid(&self, mid: &str, game_uid: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE hoyolab_accounts SET selected_uid = ?2 WHERE mid = ?1",
            params![mid, game_uid],
        )?;
        Ok(())
    }

    /// Forgets the account: its roles and sign-in records go with it.
    pub fn delete_hoyolab_account(&mut self, mid: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        for table in ["hoyolab_signins", "hoyolab_roles", "hoyolab_accounts"] {
            tx.execute(&format!("DELETE FROM {table} WHERE mid = ?1"), [mid])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The sign-in records of the account's roles.
    pub fn hoyolab_signins(&self, mid: &str) -> Result<Vec<SigninRecord>> {
        let mut select = self.conn.prepare(
            "SELECT game_uid, day, total_days, checked_at FROM hoyolab_signins
             WHERE mid = ?1",
        )?;
        let rows = select.query_map([mid], |row| {
            Ok(SigninRecord {
                game_uid: row.get(0)?,
                day: row.get(1)?,
                total_days: row.get(2)?,
                checked_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn save_hoyolab_signin(&self, mid: &str, record: &SigninRecord) -> Result<()> {
        self.conn.execute(
            "INSERT INTO hoyolab_signins (mid, game_uid, day, total_days, checked_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (mid, game_uid) DO UPDATE SET day = excluded.day,
                 total_days = excluded.total_days, checked_at = excluded.checked_at",
            params![
                mid,
                record.game_uid,
                record.day,
                record.total_days,
                record.checked_at
            ],
        )?;
        Ok(())
    }
}
