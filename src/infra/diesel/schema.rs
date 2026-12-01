::diesel::table! {
    projects (id) {
        id -> Text,
        session_id -> Text,
        user_id -> Nullable<Text>,
        name -> Text,
        language -> Text,
        created_at -> Text,
        updated_at -> Text,
    }
}

::diesel::table! {
    folders (id) {
        id -> Text,
        project_id -> Text,
        parent_id -> Nullable<Text>,
        name -> Text,
        path -> Text,
    }
}

::diesel::table! {
    files (id) {
        id -> Text,
        project_id -> Text,
        folder_id -> Text,
        name -> Text,
        path -> Text,
        size -> Integer,
        content -> Text,
    }
}

::diesel::joinable!(folders -> projects (project_id));
::diesel::joinable!(files -> projects (project_id));
::diesel::joinable!(files -> folders (folder_id));

::diesel::allow_tables_to_appear_in_same_query!(projects, folders, files);
