use crate::client::WebetuClient;

#[tokio::test]
async fn authenticate_and_print_reserved_meals() {
    let username = std::env::var("WEBETU_USERNAME").expect("WEBETU_USERNAME");
    let password = std::env::var("WEBETU_PASSWORD").expect("WEBETU_PASSWORD");

	let mut client = WebetuClient::new(username, password)
		.await
		.expect("create Webetu client")
		.with_wilaya(16);
	client.login().await.expect("authenticate with Webetu");

	let reservations = client
		.food_services()
		.get_reserved_meals()
		.await
		.expect("fetch reserved meals");



	println!("{reservations:#?}");
}
