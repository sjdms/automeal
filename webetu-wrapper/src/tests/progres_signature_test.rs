use crate::signing::sign;

#[test]
fn matches_android_signature() {
    let signature = sign("1795966148", "6955effa-26f1-4606-a37a-8bfac82da346", "");

    assert_eq!(
        signature,
        "8219a3931f0911b96ccbadb1d8dde1d2bbf0f184623d7f8bdd415f6cd1256f5d"
    );
}

#[test]

fn matches_android_signature_with_body() {
    let signature = sign(
        "1795968739",
        "5c30e7f4-20f6-48bd-8633-5b61a3a234d3",
        "{\"uuid\": \"26a85c2e-50ea-48c2-b782-b487e5afa18a\",\"wilaya\": \"16\",\"residence\": 5185793,\"token\": \"eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJkaWFzIjoiNDI3Njk3NjYiLCJleHAiOjE3OTU5ODAwNTYsImlhdCI6MTc5NTg5MzY1NiwiaWRDb21wdGUiOjI5Mjk4OTAwLCJpZEV0YWJsaXNzZW1lbnQiOjUxODYzNzIsImlkSW5kaXZpZHUiOjQwMTA3NDM2LCJtZmFDaGVja2VkIjpmYWxzZSwibWZhVG9DaGVjayI6ZmFsc2UsInJvbGVzIjoiQ2FuZGlkYXR1cmUgYXUgcHJpeCBkdSBwcsOpc2lkZW50ICwgRXR1ZGlhbnQiLCJzdWIiOiIyMDI2MzUwMzY3MDUiLCJ1c2VyTmFtZSI6IjIwMjYzNTAzNjcwNSIsInVzZXJfaWQiOjI5Mjk4OTAwLCJ1dWlkIjoiMjZhODVjMmUtNTBlYS00OGMyLWI3ODItYjQ4N2U1YWZhMThhIiwid2lsYXlhIjoiIn0.vdlXuiEaeOGq-gTSrafK-9MiA7IlBRH3ASu15_ZS_nM\"}",
    );

    assert_eq!(
        signature,
        "f98fea7bc9d817ff563cf7a92ea1a006b1feda170bd8fe20782d865f180fa925"
    )
}
